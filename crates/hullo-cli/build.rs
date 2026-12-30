//! 把 skills/ 编进二进制，让技能只有一份源。
//!
//! 仓库内以根目录 `skills/` 为唯一源；发布到 crates.io 时包只能带本目录下的文件，
//! 所以发布前由 `scripts/prepare-package.sh` 把它复制成本目录的 `skills/`（不入库），
//! 这里优先用本地副本，没有才回退到仓库根的源。

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

fn main() {
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("Cargo 会提供清单目录"));
    let local = manifest.join("skills");
    let root = if local.is_dir() { local } else { manifest.join("../../skills") };
    println!("cargo:rerun-if-changed={}", root.display());

    let mut entries = Vec::new();
    if root.is_dir() {
        collect(&root, &root, &mut entries);
    }
    entries.sort();

    let mut code = String::from("pub static SKILLS: &[(&str, &str)] = &[\n");
    for (rel, abs) in entries {
        code.push_str(&format!("    ({rel:?}, include_str!({abs:?})),\n"));
    }
    code.push_str("];\n");

    let out = PathBuf::from(env::var("OUT_DIR").expect("Cargo 会提供产物目录"));
    fs::write(out.join("skills.rs"), code).expect("写入技能清单");
}

fn collect(root: &Path, dir: &Path, out: &mut Vec<(String, String)>) {
    let Ok(read) = fs::read_dir(dir) else { return };
    for entry in read.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect(root, &path, out);
            continue;
        }
        let Ok(rel) = path.strip_prefix(root) else { continue };
        let Some(rel) = rel.to_str() else { continue };
        let Some(abs) = path.to_str() else { continue };
        out.push((rel.to_string(), abs.to_string()));
    }
}
