use crate::id::Id;
use std::fmt;

/// 装配期错误。返回它意味着应用不启动——因为界面根本没成形。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StartupError {
    /// 区内 id 重复。
    DuplicateId {
        surface: &'static str,
        id: Id,
    },
    /// 跨面归属悬空：指向的条目不存在。
    DanglingRef {
        from: &'static str,
        field: &'static str,
        id: Id,
        target: &'static str,
    },
    /// 互斥面出现第二个条目。
    MutuallyExclusive {
        surface: &'static str,
        existing: Id,
        incoming: Id,
    },
    /// 宿主入口自身失败。
    Entry(String),
}

impl fmt::Display for StartupError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StartupError::DuplicateId { surface, id } => {
                write!(f, "{surface} 区出现重复 id: {id}")
            }
            StartupError::DanglingRef {
                from,
                field,
                id,
                target,
            } => write!(
                f,
                "{from} 的 {field} 指向 {target} 条目 {id}，但该条目不存在"
            ),
            StartupError::MutuallyExclusive {
                surface,
                existing,
                incoming,
            } => write!(
                f,
                "{surface} 同一时刻至多一个条目，已有 {existing}，又注册了 {incoming}"
            ),
            StartupError::Entry(msg) => write!(f, "宿主入口初始化失败: {msg}"),
        }
    }
}

impl std::error::Error for StartupError {}

/// 意图失败。与 [`StartupError`] 的区别：这条路径上应用照常运行，只是这次请求没生效。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShellError {
    /// 条目不存在（可能已被卸载）。
    NotFound(Id),
    /// 壳已销毁，句柄失效。
    ShellGone,
}

impl fmt::Display for ShellError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ShellError::NotFound(id) => write!(f, "条目不存在: {id}"),
            ShellError::ShellGone => f.write_str("壳已销毁，句柄失效"),
        }
    }
}

impl std::error::Error for ShellError {}

/// 服务表错误。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ServiceError {
    /// 同一类型被提供了两次。
    AlreadyProvided(&'static str),
    /// 取用了一个没有任何提供方的类型。
    Missing(&'static str),
}

impl fmt::Display for ServiceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ServiceError::AlreadyProvided(t) => write!(f, "服务 {t} 已被提供，不可重复注册"),
            ServiceError::Missing(t) => write!(f, "服务 {t} 没有提供方"),
        }
    }
}

impl std::error::Error for ServiceError {}

/// 插件装配错误。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PluginError {
    Declare(String),
    Mount(String),
}

impl fmt::Display for PluginError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PluginError::Declare(m) => write!(f, "插件声明失败: {m}"),
            PluginError::Mount(m) => write!(f, "插件装配失败: {m}"),
        }
    }
}

impl std::error::Error for PluginError {}

impl From<StartupError> for PluginError {
    fn from(e: StartupError) -> Self {
        PluginError::Declare(e.to_string())
    }
}
