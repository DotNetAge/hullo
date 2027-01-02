# hullo CLI 设计

hullo 是模板型母版库：壳、栏位、槽位都由库给出，使用方只需要写插件声明。门槛落在「第一次把项目立起来」这一步——建 Rust 工程、引依赖、写启动程序、放技能与军规。CLI 就是把这一步压成一条命令。

## 命令面

```
hullo init <dir> [--name <crate>] [--hullo <src>] [--force]
hullo agents <dir> [--force]
hullo --help
```

- `init`：在 `<dir>` 下生成一个可 `cargo run` 的宿主项目，含 `.agents/skills/` 与 `AGENTS.md`。
- `agents`：只补技能与军规，用于已有项目；对 `init` 生成的目录重复执行也不产生副作用。
- `--name`：crate 名，缺省取目录名并规范成合法包名。
- `--hullo <src>`：依赖来源。`git`（缺省，指向仓库主干）或 `path:/abs/path/to/hullo/crates/hullo`。
- `--force`：覆盖已存在文件；缺省一律跳过，只报告。

## 生成树

```
<dir>/
├── Cargo.toml              包名、hullo 依赖
├── rust-toolchain.toml     nightly（GPUI 0.3 需要 nightly 特性，写死 stable 会编译失败）
├── .gitignore              /target
├── src/main.rs             AppEntry + 一个示例插件 + 一个内容视图
├── AGENTS.md               项目军规
└── .agents/skills/         hullo 技能，随二进制内嵌发布
    ├── hullo-shell-integration/
    ├── hullo-sidebar/
    ├── hullo-content-detail/
    ├── hullo-overlays-and-prefs/
    ├── hullo-plugin-authoring/
    └── hullo-agent-debug/
```

`main.rs` 只演示骨架，不复制 hello 示例的邮件业务：侧栏一节、内容一条、详情不声明，让新项目从「能跑起来的最小壳」开始，业务由插件往里长。

`AGENTS.md` 的第一条军规是「开发 hullo 应用与插件前必须先读 `.agents/skills/` 下对应技能」，附任务到技能的对照表；技能与军规同一条命令下发，避免新人凭印象写壳。

## 依赖形态

hullo 未发布到 crates.io，唯一可用的跨仓库引用是 git，因此缺省写：

```toml
hullo = { git = "https://github.com/DotNetAge/hullo.git", branch = "main" }
```

`--hullo path:` 写成本地路径依赖，供同机协作或未推送的改动使用。

组件库收起宽补丁（`vendor/gpui-component` + `[patch.crates-io]`）不写进生成物：它只在宿主自建整栏 `Sidebar` 时才需要，声明式路径由壳自己按 `ui::RAIL_WIDTH` 画。需要时按 `hullo-sidebar` 技能里的接法自行加入。

## 幂等与报告

写入前先判存在：存在则跳过并计入 `skipped`，`--force` 才覆盖。结束时打印两组清单——建了什么、跳过了什么，不打印文件内容。生成过程不发起网络请求，不执行 `git init`、不跑 `cargo`。

## 资产来源

`crates/hullo-cli/build.rs` 扫描仓库内 `skills/`，把每个文件编译进二进制；技能只有一份源，随仓库演进，CLI 不需要另抄。技能目录缺失时构建仍然通过（空清单），避免在裁剪过的源码包上失败。

## 工程归属

`crates/hullo-cli` 是独立 workspace（根 `Cargo.toml` 里 `exclude` 掉）。它只依赖 std，与 gpui 无关；挂在根 workspace 里会被根部的 `[patch.crates-io]`、nightly 工具链和 macOS 依赖一起绑住，导致 Linux/CI 上连 `cargo build -p hullo-cli` 都因 `vendor/` 路径缺失而失败。独立之后它自带 `rust-toolchain.toml`（stable），可以单独 `cargo install`、单独交叉编译。

## 发布与安装

`.github/workflows/cli.yml`：`hullo-cli-v*` 标签触发，或在 Actions 里手动运行（只出产物不发版）。四个平台各自在 runner 上原生构建，不交叉、不引 Docker：

| 平台 | target |
| --- | --- |
| Linux x86_64 | `x86_64-unknown-linux-musl`（静态，免 glibc 版本） |
| Linux aarch64 | `aarch64-unknown-linux-musl`（arm runner 原生） |
| macOS Apple Silicon | `aarch64-apple-darwin` |
| macOS Intel | `x86_64-apple-darwin` |

产物统一叫 `hullo-<target>.tar.gz`，外加一份 `SHA256SUMS`，都由 `gh` 挂到同一个 Release 上，标签名 `hullo-cli-v<版本>`。

`crates/hullo-cli/install.sh` 负责：按 `uname` 判平台（Darwin 用 `sysctl hw.optional.arm64` 纠正 Rosetta 下的误判）、按标签列表取最新 CLI 版本、下载、校验、装到 `${PREFIX:-$HOME/.local}/bin`。它支持 `HULLO_CLI_BASE_URL` 指镜像或 `file://` 本地目录、`HULLO_CLI_VERSION` 固定版本，因此可以离线验证，不必等真发布。

### Homebrew

标准做法是远程 tap，而不是本地 formula：

```
brew tap DotNetAge/hullo        # 对应仓库 DotNetAge/homebrew-hullo
brew install hullo
```

三处分工，各自只做一件事：

| 位置 | 职责 |
| --- | --- |
| `crates/hullo-cli/Formula/hullo.rb.tmpl` + `scripts/render-formula.sh` | formula 的唯一模板与渲染逻辑：四平台 `url` + 四处 `sha256` 由本次产物的 `SHA256SUMS` 填 |
| `cli.yml` 的 release 任务 | 渲染出 `hullo.rb`，与二进制、`SHA256SUMS` 一起挂到 Release |
| tap 仓库 `.github/workflows/sync.yml` | 定时或手动取最新 `hullo-cli-v*` 发布的 `hullo.rb` 资产，写进 `Formula/hullo.rb`，有变化才提交 |

因此版本号与校验和只有一个来源（发布产物），tap 里不出现手写的 `sha256`；跨仓库同步只用 tap 自身的 `GITHUB_TOKEN`，不引入任何跨库密钥。tap 仓库的内容在 `packaging/homebrew-hullo/` 留了镜像，便于改动与评审。

尚未有 `hullo-cli-v*` 发布时，tap 里没有 formula，`brew install hullo` 会报找不到——这是唯一的前置条件。

本地验证不必等发布：`HULLO_CLI_BASE_URL=file:///tmp/rel scripts/render-formula.sh 0.1.3 /tmp/rel/SHA256SUMS /tmp/homebrew-hullo/Formula/hullo.rb`，然后 `brew tap DotNetAge/hullo file:///tmp/homebrew-hullo && brew install DotNetAge/hullo/hullo`，走的就是生产那条 tap 路径。

## 非目标

- 不做模板变体选择（Tauri 式向导）、不做 `--template` 仓库。
- 不管理依赖升级、不提供 `hullo add`。
- 不自动提交、不自动 `cargo build`。
- 不做 Windows 产物：母版库本身面向 macOS 桌面。
