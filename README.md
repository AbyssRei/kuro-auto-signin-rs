# Kuro-AutoSignin（Rust 版）

自动化每日任务，轻松管理库街区论坛与游戏签到。

## 注意

仅供学习交流使用，请勿用于非法用途。

## 获取 Token

为了更好地管理文件和依赖，获取 Token 功能已迁移至 [Kuro_login](https://github.com/mxyooR/Kuro_login)。请访问该项目以获取登录相关的详细说明和支持。

## 功能说明

- 多用户配置：`config/*.yaml`，每个用户一个 YAML 文件
- 自动补全配置：当 `completed=false` 时，会自动拉取 `userId/roleId` 并写回配置
- 游戏签到：鸣潮、战双（可选开启自动补签）
- 论坛每日任务：签到、浏览 3 篇、点赞 5 次、分享 1 次，并统计金币
- 自动禁用异常账号：登录过期/用户信息异常时会把该用户 `enable=false`
- 推送：读取 `config/push.ini`，支持 `push_level`（1/2/3）与多种推送服务

## 使用说明

### 1) 配置文件（YAML）

配置文件采用 YAML 格式存放于 `config` 目录中。每个用户对应一个 YAML 文件，文件名即用户的标识（不含扩展名）。

- 如果配置不完整，程序会自动执行填充流程补全缺失信息。

示例配置文件 `config/name.yaml.example`：

```yaml
# 控制本 config 文件是否启用
enable: true
# token 必填
token: ""
# 是否完整，不完整默认系统自动补全
completed: false
# 是否自动补签
auto_reple_sign: true

# 游戏信息
game_info:
  # distinct_id 和 devCode 可选，系统会随机生成
  distinct_id: ""
  devcode: ""
  # wwroleId：鸣潮 ID（可选，默认系统获取）
  wwroleId:
  # eeeroleId：战双 ID（可选，默认系统获取）
  eeeroleId:

# 用户信息
user_info:
  # 库街区 bbs ID（可选，默认系统获取）
  userId: ""
```

#### 配置目录与前缀

- `KuroBBS_config_path`：配置目录路径（默认使用仓库内 `kuro-auto-signin-rs/config`，若不存在会尝试仓库根 `config`）
- `KuroBBS_config_prefix`：配置文件名前缀（选填）。设置后只处理带此前缀的 YAML，禁用操作也只会作用于此前缀，避免误操作其他工具的配置。

### 2) 签到流程

主程序通过 `SignInManager` 完成签到工作：

- 读取 YAML 配置，检查 `enable/token/completed`
- `completed=false` 时自动填充 `devcode/distinct_id/userId/roleId` 并写回配置
- 执行游戏签到（鸣潮、战双）与论坛任务
- 若返回“用户信息异常/登录已过期”，会自动禁用该用户

### 3) 命令行参数

运行时可添加参数调整日志级别：

- `--debug`：DEBUG
- `--error`：ERROR

### 4) 签到信息推送

在 `config/push.ini` 中设置：

- `enable=true` 启用推送
- `push_level` 推送详细程度：
  - `1`：只推送总结
  - `2`：推送所有消息的合集（单条）
  - `3`：逐条推送

推送服务的具体配置参照：config/README.md

### 5) serverId 说明

战双 `serverId` 默认写在常量中；如果不匹配，请自行抓包确认后在代码里调整。

## 环境依赖

- Rust toolchain（建议稳定版）
- 网络访问能力（请求库街区接口/推送服务）

## 运行方式

### 本地运行（推荐）

1. 构建并运行：

```bash
cd kuro-auto-signin-rs
cargo run --bin kuro-auto-signin-rs
```

2. 调试日志（可选）：

```bash
cargo run --bin kuro-auto-signin-rs -- --debug
```

3. 直接生成可执行文件：

```bash
cargo build --release
# Windows: .\target\release\kuro-auto-signin-rs.exe
# Linux/macOS: ./target/release/kuro-auto-signin-rs
```

### 青龙面板运行方法

Rust 版提供 `ql_main` 入口，逻辑对齐 Python 的 `ql_main.py`：

- `KuroBBS_push_project=1`：使用项目自带推送（读取 `push.ini` 并调用内置推送实现）
- `KuroBBS_push_project=0`：尝试调用青龙自带 `notify.send`（通过 `python3/python` 调用）。如果青龙环境缺少 `notify` 或 python 不可用，会自动兜底为项目自带推送。

> 说明：青龙容器里通常没有 Rust toolchain。
> 建议做法：在其它环境 `cargo build --release` 后，把可执行文件放进青龙容器（例如 `/ql/data/scripts/`），再用“任务”直接执行该二进制。

#### 青龙环境变量

| 名称 | 值 | 说明 |
| ---- | ---- | ---- |
| KuroBBS_config_path | /ql/data/config/ | 配置文件存放路径 |
| KuroBBS_log_level | INFO | 日志级别(INFO/DEBUG/ERROR) |
| KuroBBS_push_project | 0/1 | 是否使用项目自带推送(1=是) |
| KuroBBS_push_path | /ql/data/config/ | 推送配置文件路径(选填) |
| KuroBBS_config_prefix | kjq_ | 配置文件前缀(选填) |

#### 运行命令示例

- 直接运行（Linux/青龙容器）：

```bash
/ql/data/scripts/kuro-auto-signin-rs ql
```

如果你使用的是本仓库生成的二进制入口文件名（默认）：

```bash
/ql/data/scripts/ql_main
```

（具体二进制名取决于你拷贝进去的文件名；核心是执行 `ql_main` 入口。）

### Docker 定时模式

Rust 版提供 `task_scheduler` 入口，对齐 Python 的 `task_scheduler.py`：

- 读取 `CRON_SIGNIN`（crontab 表达式）
- 启动后立即执行一次
- 按 cron 周期执行，并增加 0~59 秒随机扰动（模拟 Python 的 `random_seconds=True`）

本地运行示例：

```bash
cd kuro-auto-signin-rs
CRON_SIGNIN="1 7 * * *" cargo run --bin task_scheduler
```

### 云函数入口

Rust 版提供 `index` 入口，对齐 Python 的 `index.handler` 语义：

- 从 stdin 读取 JSON：`{"event": {...}, "context": {...}}`
- 输出 JSON：`{"status": 200/500, "message": "..."}`

本地测试示例：

```bash
echo "{\"event\":{},\"context\":{}}" | cargo run --bin index
```

> 不同云函数平台对 Rust 的运行时/打包方式要求不同；如需部署到 SCF/FC 等平台，建议使用它们支持的自定义运行时（Custom Runtime）或容器镜像方式。

### Cloudflare Workers 入口

如果你希望在 Cloudflare Workers 上定时执行（Cron Triggers），本仓库提供了一个独立的 Workers 工程项目：

- 入口工程：[kuro-auto-signin-cfworker](https://github.com/AbyssRei/kuro-auto-signin-cfworker)
- 支持：`GET /run` 手动触发 + Cron 定时触发
- 配置：通过 `KURO_USERS`（JSON）传入多账号 token；可选 `PUSH_WEBHOOK_URL` 接收结果

使用与部署方式请查看该目录的 README。

## 日志

- 默认输出到 `./log/YYYY-MM-DD.log`
- 青龙环境若设置 `QL_LOG_PATH` 且路径存在，会输出到该目录（与 Python 版保持一致）
