use crate::app::App;
use crate::error::{PluginError, StartupError};
use gpui_kit::App as GpuiApp;

/// 宿主入口。引用了 hullo 的应用只需要实现它。
///
/// `initialize` 里做三件事：装插件、注册自有服务、设定首个活动条目。
/// 界面骨架由 hullo 提供，不需要在这里重复搭建。
pub trait AppEntry {
    fn initialize(&mut self, app: &mut App) -> Result<(), StartupError>;

    /// 退出前的收尾。缺省什么都不做。
    fn teardown(&mut self, _app: &mut App) {}
}

/// 一个功能件。
///
/// `declare` 只写声明（行、条目、设置行），此时还没有窗口；
/// `mount` 在窗口存在后调用，用来做需要应用上下文的装配（订阅、后台任务、服务注册）。
pub trait Plugin {
    fn declare(&self, _app: &mut App) -> Result<(), StartupError> {
        Ok(())
    }

    fn mount(&self, _app: &mut App, _cx: &mut GpuiApp) -> Result<(), PluginError> {
        Ok(())
    }
}
