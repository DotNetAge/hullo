#!/bin/sh
# 发布前把仓库根的 skills/ 复制到本 crate 内，crates.io 的包只能带本目录下的文件。
#
#   scripts/prepare-package.sh
#
# 复制物被 .gitignore 排除；仓库里始终只有根 skills/ 一份源。

set -eu

here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
crate=$(CDPATH= cd -- "$here/.." && pwd)
root=$(CDPATH= cd -- "$crate/../.." && pwd)

src="$root/skills"
dst="$crate/skills"

[ -d "$src" ] || {
    echo "找不到根目录的 skills：$src" >&2
    exit 1
}

rm -rf "$dst"
cp -R "$src" "$dst"
count=$(find "$dst" -name SKILL.md | wc -l | tr -d ' ')
echo "已复制 ${count} 份技能到 ${dst}"
[ "$count" -gt 0 ] || {
    echo "复制结果是空的，终止" >&2
    exit 1
}
