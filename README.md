# new-api 使用日志统计工具

从 new-api 实例拉取使用日志，汇总 Token 使用量，并输出到命令行或 HTML 报告。

## 功能

- 交互式登录配置（`natl login`），密码以混淆格式存储于本地 `config.toml`。
- 分页拉取消费类型（`type=2`）日志，保存到本地 SQLite。
- 统计：总 Token = 输入 + 输出 + 缓存读 + 缓存写，按模型分类汇总。
- 子命令：
  - `login`：交互式登录并保存配置（支持 `-b/-u/-p` 非交互式参数）。
  - `logout`：登出并删除本地配置。
  - `sync`：登录并同步日志，完成后输出统计。
  - `report`：直接读取本地数据库输出统计。
  - `web`：同步日志并生成本地 HTML 报告（含图表/热力图），用浏览器打开。

## 运行环境

- Rust 1.85+（`edition = "2024"`）
- 网络可访问 new-api 实例

## 构建

```bash
cargo build --release
```

编译产物：`target/release/natl.exe`（Windows）或 `target/release/natl`（Linux/macOS）。

> 注：包名为 `napi_tl`，二进制产物名为 `natl`（见 `Cargo.toml` 的 `[[bin]]` 段）。

## 首次使用

```bash
# 交互式登录（会提示输入地址、用户名、密码，密码不回显）
./target/release/natl.exe login
```

也可非交互式（脚本/CI 场景）：

```bash
./target/release/natl.exe login -b https://llm.example.com -u myuser -p mypass
# 或双横杠长参数（支持前缀缩写）
./target/release/natl.exe login --b https://llm.example.com --u myuser --p mypass
```

登录后配置写入 `config.toml`，密码以 `enc1:<hex>` 混淆格式存储。

> 安全提示：该混淆仅防止密码被肉眼看到或误传 git，**不是加密安全**，可被逆向。如需更强保护请手动配置 `access_token` 模式或使用系统密钥环。

## 常用命令

```bash
# 同步日志并输出统计
./target/release/natl.exe sync

# 仅查看本地统计（不联网）
./target/release/natl.exe report

# 同步并生成 HTML 报告（自动打开浏览器）
./target/release/natl.exe web

# 登出并删除本地配置
./target/release/natl.exe logout

# 查看帮助与版本
./target/release/natl.exe --help
./target/release/natl.exe --version
```

## 配置文件

`natl login` 会自动生成 `config.toml`。如需手动编辑高级字段，参考 `config.example.toml`：

```toml
base_url = "https://your-newapi-domain.com"
username = "your_username"
password = "enc1:<混淆后的hex>"   # login 自动生成；手动填明文也可识别
page_size = 100            # 每页条数，new-api 目前最大返回 100
db_path = "data/logs.db"   # 本地数据库路径

# 可选：只同步某段时间的日志
# start_date = "2026-06-01"
# end_date = "2026-06-30"

# 可选：站点开启验证码时，用预生成的 Access Token 兜底（须同时填 user_id）
# access_token = ""
# user_id = 0
```

> 注意：`config.toml` 含密码，已加入 `.gitignore`，请勿提交。

## 说明

- 登录后程序自动判断角色：管理员（`role >= 10`）调用 `/api/log/`，普通用户调用 `/api/log/self`。
- `access_token` 兜底模式下硬编码 `role=100`，必须同时提供 `user_id`，否则报错。
- `web` 子命令会先执行 `sync` 再生成报告；只想基于本地已有数据出报告，用 `report`。
- 报告按北京时间（+8）聚合日数据。
