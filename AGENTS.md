# AGENTS.md

Rust CLI，从 new-api 实例拉取消费日志到本地 SQLite，汇总 Token 使用量并输出（命令行 / HTML 报告）。

## 常用命令

- `cargo build --release` —— 产物 `target/release/natl.exe`（Windows）/ `target/release/natl`（类 Unix）；包名 `napi_tl`，二进制名 `natl`（见 `Cargo.toml` 的 `[[bin]]` 段）
- `cargo run -- <子命令>` —— 五个子命令：`login`、`logout`、`sync`、`report`、`web`
- `cargo clippy` —— 仓库无 rustfmt.toml / clippy.toml / CI，验证只能靠 `cargo build` + `cargo clippy`，**无测试套件**
- 工具链：`edition = "2024"`，需 rustc ≥ 1.85

## 运行前置

- 首次使用必须 `natl login`：交互式输入 base_url/username/password（密码不回显，用 `rpassword`），或非交互式 `-b/-u/-p`（也支持 `--b/--u/--p` 前缀缩写，clap `infer_long_args`）
- `login` 会写 `config.toml`，密码以 `enc1:<hex>` 混淆格式存储（XOR+hex，**仅防误传不防逆向**）；`load` 时自动识别前缀解混淆，无前缀视为旧明文（向后兼容）
- `logout` 删除整个 `config.toml`
- `sync`/`report`/`web` 运行前会校验已登录（`Config::is_logged_in`），未登录时**自动进入 `login` 流程**，登录成功后继续执行原命令（见 `main::require_login`）
- `config.toml` 已被 `.gitignore`（含密码），可用 `-c/--config <path>` 覆盖默认路径
- `db_path` 父目录会在启动时自动创建（`config::Config::ensure_dirs`）
- `base_url` 清洗：`trim()` → 无 `http://`/`https://` 前缀补 `https://` → 去尾斜杠（`config::normalize_base_url`）

## 关键行为（非显而易见，容易踩坑）

- **`web` 子命令会先执行 `sync` 再生成报告**（见 `src/main.rs` 的 `Commands::Web` 分支），不是纯本地操作。只想基于本地已有数据出报告，用 `report`，或手动 `sync` 后再改用本地逻辑。
- 角色决定接口路径：`role >= 10` 走 `/api/log/`（管理员），否则走 `/api/log/self`（普通用户）。`access_token` 兜底模式下硬编码 `role=100`，且**必须同时提供 `user_id`** 否则 `bail!`。
- 增量同步：起点 = `cfg.start_date` 对应时间戳，否则取数据库中 `type=2` 的 `MAX(created_at)`。改同步逻辑时注意这个 OR 关系。
- 只统计 `log_type == 2`（消费类型），`stats::aggregate` 和 `web` 的日聚合都会跳过其他类型。
- 缓存 token 来自日志 `other` 字段的 JSON（`models::LogItem::parse_other`）：`cache_tokens` = 缓存读，`cache_creation_tokens` = 缓存写。新增 token 维度时从这里扩展。
- 网络重试：登录遇到 429/5xx 重试最多 10 次（指数退避 `2^n`），日志拉取 5 次；分页之间 `sleep 150ms`。调整限流策略时留意。
- `rusqlite` 启用 `bundled` feature，**无需系统安装 SQLite**，构建会自带。
- 写入用 `INSERT OR REPLACE`（主键 `id`），重复同步幂等。
- `web` 报告按**北京时间（+8）**聚合日数据（`web::beijing_offset`），不要按 UTC 切日。
- `config::Config::load` 会自动 `trim_end_matches('/')` 去掉 `base_url` 尾斜杠，拼接 URL 时无需再处理。

## 模块边界

- `main.rs` —— clap CLI 入口（`natl` + `infer_long_args`），`Login`/`Logout`/`Sync`/`Report`/`Web` 五分支分发
- `client.rs` —— `NewApiClient`：登录 + 分页拉取 + 重试，导出 `user_id`/`role`/`username`
- `config.rs` —— TOML 反序列化 + `save` + `normalize_base_url` + 密码混淆（`obfuscate`/`deobfuscate`）+ `is_logged_in` + 目录创建
- `db.rs` —— SQLite schema（`logs` 表 + 三个索引）、`insert_logs`、`max_created_at`、`load_all_logs`
- `models.rs` —— API 响应与 `LogItem` 反序列化，`parse_other` 解析缓存 token
- `stats.rs` —— `aggregate` 聚合 + `print_summary` 命令行表格
- `web.rs` —— HTML 报告生成（内嵌 Chart.js CDN）、热力图、趋势图，`build_and_open` 写 `data/report.html` 并调系统浏览器

## 约定

- 用户可见输出与日志均为中文（`println!`/`eprintln!` 文案、HTML 标题、错误信息）。
- 整个仓库无外部测试/基准；新增功能建议补 `#[cfg(test)]` 模块或集成测试。
