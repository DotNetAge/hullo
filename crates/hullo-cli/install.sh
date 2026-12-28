#!/bin/sh
# hullo 脚手架安装脚本：下载对应平台的二进制并放到 PATH。
#
#   curl -fsSL https://raw.githubusercontent.com/DotNetAge/hullo/main/crates/hullo-cli/install.sh | sh
#
# 可选环境变量：
#   HULLO_CLI_VERSION   指定版本（缺省取最新 hullo-cli 发布）
#   HULLO_CLI_BASE_URL  自定义下载根地址（镜像或本地目录的 file:// 地址）
#   PREFIX              安装前缀，默认 $HOME/.local（可执行文件落到 bin/）

set -eu

repo="DotNetAge/hullo"

say() { printf '%s\n' "$*"; }
die() {
    printf 'hullo 安装失败：%s\n' "$*" >&2
    exit 1
}

need() {
    command -v "$1" >/dev/null 2>&1 || die "缺少 $1，请先安装"
}

need curl
need tar

os=$(uname -s)
arch=$(uname -m)

# Rosetta 下 uname -m 会报 x86_64，按内核能力判真实架构，避免给 Apple Silicon 装 Rosetta 版。
if [ "$os" = "Darwin" ] && [ "$(sysctl -n hw.optional.arm64 2>/dev/null || echo 0)" = "1" ]; then
    arch=arm64
fi

case "$os" in
    Darwin) os_part="apple-darwin" ;;
    Linux) os_part="unknown-linux-musl" ;;
    *) die "不支持的平台 $os（目前提供 macOS 与 Linux）" ;;
esac

case "$arch" in
    arm64 | aarch64) arch_part="aarch64" ;;
    x86_64 | amd64) arch_part="x86_64" ;;
    *) die "不支持的架构 $arch" ;;
esac

target="$arch_part-$os_part"

base_url="${HULLO_CLI_BASE_URL:-}"
version="${HULLO_CLI_VERSION:-}"

if [ -z "$base_url" ]; then
    api="https://api.github.com/repos/$repo/releases?per_page=30"
    # 从发布列表里取第一个 hullo-cli 标签；GUI 发布与 CLI 发布共用一个仓库。
    version=$(curl -fsSL "$api" \
        | grep -o '"tag_name"[[:space:]]*:[[:space:]]*"hullo-cli-v[^"]*"' \
        | head -1 | sed 's/.*hullo-cli-v//; s/"$//')
    [ -n "$version" ] || die "没有找到 hullo-cli 的发布，可先设置 HULLO_CLI_VERSION"
    base_url="https://github.com/$repo/releases/download/hullo-cli-v$version"
else
    [ -n "$version" ] || version="${HULLO_CLI_VERSION:-0.0.0}"
fi

asset="hullo-$target.tar.gz"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

say "安装 hullo ${version}（${target}）"
curl -fsSL -o "$tmp/$asset" "$base_url/$asset" || die "下载失败：$base_url/$asset"
curl -fsSL -o "$tmp/SHA256SUMS" "$base_url/SHA256SUMS" || die "下载校验和失败"

expected=$(grep " $asset\$" "$tmp/SHA256SUMS" | awk '{print $1}')
[ -n "$expected" ] || die "校验和里没有 $asset"
if command -v sha256sum >/dev/null 2>&1; then
    actual=$(sha256sum "$tmp/$asset" | awk '{print $1}')
else
    actual=$(shasum -a 256 "$tmp/$asset" | awk '{print $1}')
fi
[ "$expected" = "$actual" ] || die "校验和不匹配（期望 ${expected}，实际 ${actual}）"

tar -xzf "$tmp/$asset" -C "$tmp"
[ -x "$tmp/hullo" ] || die "压缩包结构不对，没有找到 hullo"

prefix="${PREFIX:-$HOME/.local}"
mkdir -p "$prefix/bin"
mv "$tmp/hullo" "$prefix/bin/hullo"

say "已安装到 $prefix/bin/hullo"
case ":$PATH:" in
    *":$prefix/bin:"*) ;;
    *) say "提示：把 $prefix/bin 加进 PATH，例如 export PATH=\"$prefix/bin:\$PATH\"" ;;
esac
say "试一下：hullo --help"
