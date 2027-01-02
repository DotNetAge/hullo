//! 内置助手的运行期界面控制面：由 hullo 统一起控制面、统一把凭证递给助手子进程。
//!
//! 宿主只需两行：在 `AppEntry::initialize` 末尾调一次 [`install`]，在启动受信任的
//! 助手子进程时调一次 [`inject_env`]。地址只绑回环，令牌由系统熵源随机生成，
//! 只经子进程环境变量传递，不进命令行参数、不落盘；外部客户端默认连不上。
//!
//! 不做全局 `set_var` 自动继承：那会把控制令牌泄露给终端、git 等所有子进程，
//! 也会在多线程进程中带来环境变量数据竞争。显式递给受信任子进程，凭证血缘可审计。

use std::io::Read;
use std::process::Command;
use std::sync::OnceLock;

use crate::{ControlConfig, ControlHandle};
use hullo::App as HulloApp;

/// 控制面监听地址变量名。助手内核按这个名字连回宿主。
pub const ADDR_ENV: &str = "HULLO_UI_ADDR";
/// 控制面共享令牌变量名。只走环境变量，不进 argv。
pub const TOKEN_ENV: &str = "HULLO_UI_TOKEN";
/// 本机联调时可指定固定令牌；不设则每次启动都从系统熵源重新生成。
pub const TOKEN_OVERRIDE_ENV: &str = "HULLO_UI_BRIDGE_TOKEN";

static CONTROL: OnceLock<ControlHandle> = OnceLock::new();

/// 启动给内置助手用的控制面，并把实际地址与令牌记在进程内供 [`inject_env`] 使用。
///
/// 失败只返回错误，不阻断应用启动：助手少一件界面工具，界面照常能用。
/// 每个进程只需调用一次。
pub fn install(app: &mut HulloApp, app_name: impl Into<String>) -> std::io::Result<ControlHandle> {
    let token = match std::env::var(TOKEN_OVERRIDE_ENV) {
        Ok(token) if !token.trim().is_empty() => token,
        _ => random_token()?,
    };
    let addr = "127.0.0.1:0"
        .parse()
        .expect("回环随机端口地址字面量必然合法");
    let handle = crate::install_with(app, app_name, ControlConfig { addr, token })?;
    let _ = CONTROL.set(handle.clone());
    eprintln!("hullo-agent: 运行期界面控制面已就绪 {}", handle.addr);
    Ok(handle)
}

/// 把控制面地址与令牌注入一个受信任的子进程。
///
/// 返回 `false` 表示控制面未启动，调用方按没有界面工具继续即可。
pub fn inject_env(cmd: &mut Command) -> bool {
    match CONTROL.get() {
        Some(handle) => {
            inject_into(cmd, handle);
            true
        }
        None => false,
    }
}

/// 当前进程内已启动的控制面句柄（只读查询）。
pub fn control_handle() -> Option<&'static ControlHandle> {
    CONTROL.get()
}

fn inject_into(cmd: &mut Command, handle: &ControlHandle) {
    cmd.env(ADDR_ENV, handle.addr.to_string())
        .env(TOKEN_ENV, &handle.token);
}

/// 32 位十六进制随机令牌，来自系统熵源。
fn random_token() -> std::io::Result<String> {
    let mut bytes = [0u8; 16];
    let mut file = std::fs::File::open("/dev/urandom")?;
    file.read_exact(&mut bytes)?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsStr;

    #[test]
    fn inject_passes_addr_and_token_only_through_env() {
        let handle = ControlHandle {
            addr: "127.0.0.1:45678".parse().unwrap(),
            token: "test-token".into(),
        };
        let mut cmd = Command::new("true");
        inject_into(&mut cmd, &handle);
        let vars: Vec<_> = cmd.get_envs().collect();
        assert!(vars.contains(&(
            OsStr::new(ADDR_ENV),
            Some(OsStr::new("127.0.0.1:45678"))
        )));
        assert!(vars.contains(&(OsStr::new(TOKEN_ENV), Some(OsStr::new("test-token")))));
        assert!(!cmd
            .get_args()
            .any(|a| a.to_string_lossy().contains("test-token")));
    }

    #[test]
    fn random_token_is_32_hex_and_varies() {
        let a = random_token().unwrap();
        let b = random_token().unwrap();
        assert_eq!(a.len(), 32);
        assert!(a.chars().all(|c| c.is_ascii_hexdigit()));
        assert_ne!(a, b);
    }
}
