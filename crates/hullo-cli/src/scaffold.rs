use std::fs;
use std::io;
use std::path::{Path, PathBuf};

include!(concat!(env!("OUT_DIR"), "/skills.rs"));

const MAIN_RS: &str = include_str!("../template/main.rs");
const AGENTS_MD: &str = include_str!("../template/AGENTS.md");
const GITIGNORE: &str = "/target\n";

const TOOLCHAIN: &str = "# GPUI 0.3 依赖 nightly 才稳定的语言特性，stable 会编译失败。\n\
[toolchain]\n\
channel = \"nightly\"\n\
profile = \"minimal\"\n";

/// 依赖来源：跨仓库引用只能走 git，同机协作走路径。
pub enum HulloDep {
    Git,
    Path(PathBuf),
}

#[derive(Default)]
pub struct Report {
    pub created: Vec<PathBuf>,
    pub skipped: Vec<PathBuf>,
}

impl Report {
    fn create(&mut self, path: PathBuf) {
        self.created.push(path);
    }

    fn skip(&mut self, path: PathBuf) {
        self.skipped.push(path);
    }

    pub fn is_empty(&self) -> bool {
        self.created.is_empty() && self.skipped.is_empty()
    }
}

/// 生成一个可 `cargo run` 的宿主项目。
pub fn init(root: &Path, name: &str, dep: &HulloDep, force: bool) -> io::Result<Report> {
    let mut report = Report::default();
    fs::create_dir_all(root)?;

    write(root, Path::new("Cargo.toml"), &manifest(name, dep), force, &mut report)?;
    write(root, Path::new("rust-toolchain.toml"), TOOLCHAIN, force, &mut report)?;
    write(root, Path::new(".gitignore"), GITIGNORE, force, &mut report)?;
    write(
        root,
        Path::new("src/main.rs"),
        &MAIN_RS.replace("__APP__", name),
        force,
        &mut report,
    )?;
    write(
        root,
        Path::new("AGENTS.md"),
        &AGENTS_MD.replace("__APP__", name),
        force,
        &mut report,
    )?;

    let agents = agents(root, force)?;
    report.created.extend(agents.created);
    report.skipped.extend(agents.skipped);
    Ok(report)
}

/// 只补 `.agents/skills/`，用于已有项目或升级依赖后重放技能。
pub fn agents(root: &Path, force: bool) -> io::Result<Report> {
    let mut report = Report::default();
    for (rel, body) in SKILLS {
        let rel = Path::new(".agents/skills").join(rel);
        write(root, &rel, body, force, &mut report)?;
    }
    Ok(report)
}

fn write(
    root: &Path,
    rel: &Path,
    body: &str,
    force: bool,
    report: &mut Report,
) -> io::Result<()> {
    let path = root.join(rel);
    if path.exists() && !force {
        report.skip(rel.to_path_buf());
        return Ok(());
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(&path, body)?;
    report.create(rel.to_path_buf());
    Ok(())
}

fn manifest(name: &str, dep: &HulloDep) -> String {
    let dep = match dep {
        HulloDep::Git => {
            "hullo = { git = \"https://github.com/DotNetAge/hullo.git\", branch = \"main\" }"
                .to_string()
        }
        HulloDep::Path(path) => {
            let path = path.display().to_string().replace('\\', "/");
            format!("hullo = {{ path = \"{path}\" }}")
        }
    };

    format!(
        "[package]\n\
         name = \"{name}\"\n\
         version = \"0.1.0\"\n\
         edition = \"2024\"\n\
         \n\
         [dependencies]\n\
         {dep}\n"
    )
}

/// 二进制里编进了几份技能文件；为 0 说明构建时没有 `skills/`，生成的脚手架会缺技能。
pub fn skill_count() -> usize {
    SKILLS.len()
}
