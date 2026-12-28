//! hullo CLI：把「建工程、引依赖、写启动程序、放技能与军规」压成一条命令。

mod scaffold;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use scaffold::{HulloDep, Report};

const HELP: &str = "\
hullo — 项目脚手架

用法：
  hullo init <dir> [--name <crate>] [--hullo <src>] [--force]
  hullo agents <dir> [--force]
  hullo --help

选项：
  --name <crate>   crate 名，缺省取目录名
  --hullo <src>    依赖来源：git（缺省）或 path:/abs/path/to/hullo/crates/hullo
  --force          覆盖已存在文件（缺省一律跳过）
";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: &[String]) -> Result<(), String> {
    let Some(command) = args.first().map(String::as_str) else {
        print!("{HELP}");
        return Ok(());
    };

    match command {
        "--help" | "-h" | "help" => {
            print!("{HELP}");
            Ok(())
        }
        "init" => {
            let (dir, options) = parse(&args[1..])?;
            let dir = dir.ok_or("hullo init 需要一个目录名")?;
            ensure_skills()?;
            let name = options.name.unwrap_or_else(|| crate_name(&dir));
            let report = scaffold::init(Path::new(&dir), &name, &options.dep, options.force)
                .map_err(|err| format!("生成 {dir} 失败: {err}"))?;
            println!("已生成宿主项目 {dir}（crate: {name}）");
            print_report(&report);
            println!("\n下一步：cd {dir} && cargo run");
            Ok(())
        }
        "agents" => {
            let (dir, options) = parse(&args[1..])?;
            let dir = dir.ok_or("hullo agents 需要一个目录名")?;
            ensure_skills()?;
            let report = scaffold::agents(Path::new(&dir), options.force)
                .map_err(|err| format!("释放技能到 {dir} 失败: {err}"))?;
            println!("已释放技能到 {dir}/.agents/skills");
            print_report(&report);
            Ok(())
        }
        other => Err(format!("未知子命令 {other}\n\n{HELP}")),
    }
}

struct Options {
    name: Option<String>,
    dep: HulloDep,
    force: bool,
}

/// 技能是产品的一部分：二进制里没有技能说明构建时缺 `skills/`，此时生成的项目会缺军规与技能。
fn ensure_skills() -> Result<(), String> {
    if scaffold::skill_count() == 0 {
        return Err("这个 hullo 二进制里没有内置技能，生成的项目会缺 `.agents/skills`。\n\
             请用带 `skills/` 目录的源码构建：cargo install --path crates/hullo-cli"
            .to_string());
    }
    Ok(())
}

fn parse(args: &[String]) -> Result<(Option<String>, Options), String> {
    let mut dir = None;
    let mut name = None;
    let mut dep = HulloDep::Git;
    let mut force = false;
    let mut iter = args.iter();

    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--force" => force = true,
            "--name" => {
                name = Some(iter.next().ok_or("--name 需要一个 crate 名")?.to_string());
            }
            "--hullo" => {
                let src = iter.next().ok_or("--hullo 需要一个来源：git 或 path:/abs/path")?;
                dep = match src.as_str() {
                    "git" => HulloDep::Git,
                    other => match other.strip_prefix("path:") {
                        Some(path) if !path.is_empty() => HulloDep::Path(PathBuf::from(path)),
                        _ => return Err(format!("--hullo 只接受 git 或 path:前缀，收到 {other}")),
                    },
                };
            }
            other if other.starts_with("--") => return Err(format!("未知选项 {other}")),
            other => {
                if dir.is_some() {
                    return Err(format!("多余的参数 {other}"));
                }
                dir = Some(other.to_string());
            }
        }
    }

    Ok((dir, Options { name, dep, force }))
}

fn crate_name(dir: &str) -> String {
    let base = Path::new(dir)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("app");

    let mut name = String::with_capacity(base.len());
    for ch in base.chars() {
        if ch.is_ascii_alphanumeric() {
            name.push(ch.to_ascii_lowercase());
        } else if !name.ends_with('-') {
            name.push('-');
        }
    }

    let trimmed = name.trim_matches('-').to_string();
    if trimmed.is_empty() || trimmed.starts_with(|c: char| c.is_ascii_digit()) {
        format!("app-{trimmed}")
    } else {
        trimmed
    }
}

fn print_report(report: &Report) {
    if report.is_empty() {
        println!("  没有文件需要写入");
        return;
    }
    for path in &report.created {
        println!("  建   {}", path.display());
    }
    for path in &report.skipped {
        println!("  跳过 {}（已存在，覆盖加 --force）", path.display());
    }
}
