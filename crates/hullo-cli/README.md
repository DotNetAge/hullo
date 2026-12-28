# hullo-cli

hullo 的脚手架。一条命令把宿主工程、军规与开发技能一起立起来。

```bash
hullo init my-app          # 生成项目
cd my-app && cargo run     # 已能编译运行
```

生成物：

```
my-app/
├── Cargo.toml            hullo 依赖
├── rust-toolchain.toml   nightly（GPUI 需要）
├── src/main.rs           AppEntry + 示例插件
├── AGENTS.md             工程规约，第一条是「先读 .agents/skills/」
└── .agents/skills/       hullo-* 开发技能
```

## 安装

Homebrew（首选，macOS / Linux 通用）：

```bash
brew tap DotNetAge/hullo
brew install hullo
```

没有 Homebrew 时用安装脚本（macOS / Linux）：

```bash
curl -fsSL https://raw.githubusercontent.com/DotNetAge/hullo/main/crates/hullo-cli/install.sh | sh
```

从源码装：

```bash
cargo install --path crates/hullo-cli      # 仓库内
cargo install --git https://github.com/DotNetAge/hullo hullo-cli   # 远程
```

本 crate 是独立 workspace，只依赖 std，用稳定版工具链即可；它不依赖 gpui，所以不需要 macOS，也不需要仓库根那个为 GPUI 准备的 nightly。

## 命令

```
hullo init <dir> [--name <crate>] [--hullo git|path:<dir>] [--force]
hullo agents <dir> [--force]
```

- `init`：生成骨架。已存在文件默认跳过，`--force` 才覆盖。
- `agents`：只重放 `.agents/skills/`，用于升级依赖后的存量项目。
- `--hullo path:` 把依赖指向本地检出，缺省用 git 主干。

生成过程不联网、不执行 `git init`、不跑 `cargo`。

## 发布

`.github/workflows/cli.yml` 在 `hullo-cli-v*` 标签上构建四个平台（linux x86_64/aarch64 musl、macOS aarch64/x86_64）并上传 `hullo-<target>.tar.gz` 与 `SHA256SUMS`；`install.sh` 按平台选包并校验。
