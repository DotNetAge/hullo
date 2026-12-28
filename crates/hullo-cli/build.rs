//! 把仓库内 skills/ 编进二进制，让技能只有一份源。

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

fn main() {
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("Cargo 会提供清单目录"));
    let root = manifest.join("../../skills");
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
