#!/bin/sh
# 用发布产物的校验和渲染 Homebrew formula。
#
#   scripts/render-formula.sh <version> <SHA256SUMS> <out.rb>
#
# 环境变量 HULLO_CLI_BASE_URL 可换成镜像地址或 file:// 本地目录，便于离线验证。

set -eu

[ $# -eq 3 ] || {
    echo "用法：$0 <version> <SHA256SUMS> <out.rb>" >&2
    exit 2
}

version="$1"
sums="$2"
out="$3"
here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
tmpl="$here/../Formula/hullo.rb.tmpl"
base_url="${HULLO_CLI_BASE_URL:-https://github.com/DotNetAge/hullo/releases/download/hullo-cli-v$version}"

[ -f "$tmpl" ] || {
    echo "找不到模板 $tmpl" >&2
    exit 1
}

sha() {
    name="hullo-$1.tar.gz"
    value=$(awk -v want="$name" '$2 == want { print $1 }' "$sums")
    [ -n "$value" ] || {
        echo "校验和里没有 $name" >&2
        exit 1
    }
    printf '%s' "$value"
}

mac_arm=$(sha aarch64-apple-darwin)
mac_intel=$(sha x86_64-apple-darwin)
linux_arm=$(sha aarch64-unknown-linux-musl)
linux_intel=$(sha x86_64-unknown-linux-musl)

sed \
    -e "s|__BASE_URL__|$base_url|g" \
    -e "s|__VERSION__|$version|g" \
    -e "s|__SHA_MAC_ARM__|$mac_arm|g" \
    -e "s|__SHA_MAC_INTEL__|$mac_intel|g" \
    -e "s|__SHA_LINUX_ARM__|$linux_arm|g" \
    -e "s|__SHA_LINUX_INTEL__|$linux_intel|g" \
    "$tmpl" >"$out"

echo "已生成 ${out}（${version}）"
