//! hullo：三栏式桌面应用外壳。
//!
//! 引入即得固定三栏母版（Sidebar / Content / Detail）与四个覆盖面（Toolbar / Overlay /
//! Sheet / Floater），外加设置页。功能以插件装配的方式填入，壳内不含任何预制条目。
//!
//! 设计文档见仓库根目录 `DESIGN.md`、`DESIGN-SURFACES.md`、`DESIGN-UI.md`。

pub mod app;
#[cfg(feature = "agent")]
pub mod agent;
pub mod error;
pub mod events;
pub mod host;
pub mod id;
pub mod mediator;
pub mod plugin;
pub mod shell;
pub mod sheet;
pub mod state;
pub mod surfaces;
pub mod theme;
pub mod ui;
pub mod validate;
pub mod view;

pub use app::{
    App, activate, describe_services, expand_detail, run, run_with_assets, show_detail,
    show_settings,
};
pub use error::{PluginError, ServiceError, ShellError, StartupError};
pub use events::{Event, Events, Subscription, ANY};
pub use host::ShellHost;
pub use id::Id;
pub use mediator::{Service, ServiceContext};
pub use plugin::{AppEntry, Plugin};
pub use shell::Shell;
pub use state::{IntentOutcome, Layout, SettingsState, ShellCore};
pub use surfaces::*;
pub use validate::validate;
pub use view::View;

pub use gpui_kit;
pub use gpui_kit::*;

/// 组件库的侧栏组件，供宿主在 `SidebarRegistry::content` 里自建整栏内容。
///
/// 从这里取而不是直接依赖 `gpui_kit`：本仓对 `Sidebar` 打了可配收起宽的补丁
/// （`Sidebar::collapsed_width`），母版的栏位宽 100 靠它落地。
pub use gpui_kit::component::sidebar as sidebar_kit;

pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}
