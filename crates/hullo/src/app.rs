use crate::error::StartupError;
use crate::host::ShellHost;
use crate::id::Id;
use crate::mediator::ServiceContext;
use crate::plugin::{AppEntry, Plugin};
use crate::state::ShellCore;
use crate::surfaces::{
    ContentRegistry, DetailRegistry, FloaterRegistry, OverlayRegistry, SettingsRegistry,
    SheetRegistry, SidebarRegistry, ToolbarRegistry,
};
use gpui_kit::{AppContext as _, AssetSource, Bounds, Point, TaskExt as _, WindowBounds, WindowOptions, point, px, size};
use std::cell::RefCell;
use std::rc::Rc;

/// 装配期的工作台。插件与宿主入口都通过它写声明。
pub struct App {
    pub core: ShellCore,
    pub services: ServiceContext,
    plugins: Vec<Box<dyn Plugin>>,
    /// 壳创建后才有的意图服务。视图拿这个槽，不必知道壳的实体类型。
    host_slot: HostSlot,
    /// 产品名：窗口标题用。模板由各家填自己的名，不写死母版的名字。
    product_name: String,
}

/// 意图服务的延迟槽。
///
/// 装配期壳还不存在，但视图需要“以后能调壳”。槽在壳创建时填入，
/// 壳销毁时清空，因此视图不会拿到悬空句柄。
pub type HostSlot = Rc<RefCell<Option<Rc<dyn ShellHost>>>>;

impl App {
    pub fn new() -> Self {
        let services = ServiceContext::new();
        // 总线随应用一起生：插件在 `declare` 阶段就能订阅，不必等窗口。
        services
            .provide(Rc::new(crate::events::Events::new()))
            .expect("总线是第一个登记的服务，不可能重复");
        #[cfg(feature = "agent")]
        services
            .provide(Rc::new(crate::agent::AgentRegistry::new()))
            .expect("控制面注册表随应用一起生，不可能重复");
        App {
            core: ShellCore::new(),
            services,
            plugins: Vec::new(),
            host_slot: Rc::new(RefCell::new(None)),
            product_name: "hullo".into(),
        }
    }

    /// 声明产品名：窗口标题显示它，不填就是母版自己的名字。
    pub fn product_name(&mut self, name: impl Into<String>) -> &mut Self {
        self.product_name = name.into();
        self
    }

    /// 取意图服务的槽。装配期登记视图时把它交给视图。
    pub fn host_slot(&self) -> HostSlot {
        self.host_slot.clone()
    }

    pub fn sidebar(&mut self) -> &mut SidebarRegistry {
        &mut self.core.surfaces.sidebar
    }

    pub fn content(&mut self) -> &mut ContentRegistry {
        &mut self.core.surfaces.content
    }

    pub fn detail(&mut self) -> &mut DetailRegistry {
        &mut self.core.surfaces.detail
    }

    pub fn toolbar(&mut self) -> &mut ToolbarRegistry {
        &mut self.core.surfaces.toolbar
    }

    pub fn overlay(&mut self) -> &mut OverlayRegistry {
        &mut self.core.surfaces.overlay
    }

    pub fn sheet(&mut self) -> &mut SheetRegistry {
        &mut self.core.surfaces.sheet
    }

    pub fn floater(&mut self) -> &mut FloaterRegistry {
        &mut self.core.surfaces.floater
    }

    pub fn settings(&mut self) -> &mut SettingsRegistry {
        &mut self.core.surfaces.settings
    }

    pub fn services(&mut self) -> &mut ServiceContext {
        &mut self.services
    }

    /// 事件总线。装配期登记，插件之间靠它通报事件，不互相持有句柄。
    pub fn events(&self) -> Rc<crate::events::Events> {
        self.services
            .require::<crate::events::Events>()
            .expect("总线由 App::new 登记，取不到说明服务表被清过")
    }

    /// 安装一个插件。装配顺序即声明顺序。
    pub fn install(&mut self, plugin: impl Plugin + 'static) -> &mut Self {
        self.plugins.push(Box::new(plugin));
        self
    }

    /// 交给壳：编排状态、服务表与意图服务槽；装配期的插件列表到此为止。
    pub fn into_parts(mut self) -> (ShellCore, ServiceContext, HostSlot) {
        self.core.product_name = self.product_name.clone();
        (self.core, self.services, self.host_slot)
    }
}

impl Default for App {
    fn default() -> Self {
        Self::new()
    }
}

/// 启动应用，使用框架默认资产源（gpui-kit 的常用图标集）。
pub fn run<E: AppEntry>(entry: E) -> Result<(), StartupError> {
    run_with_assets(entry, gpui_kit::assets::Assets)
}

/// 启动应用，并指定应用资产源。
///
/// 壳自带控件只使用默认图标集内的图标；宿主注册的图标能画出多少，取决于这里传入的
/// 资产源。`gpui-kit` 的 `Assets` 只打包常用图标，需要整套 lucide 时改用
/// `gpui_kit::assets::AllAssets`，或用 `icon_assets!` 拼出自有资产源。
pub fn run_with_assets<E: AppEntry, A: AssetSource>(
    mut entry: E,
    assets: A,
) -> Result<(), StartupError> {
    let mut app = App::new();
    entry.initialize(&mut app)?;

    let plugins = std::mem::take(&mut app.plugins);
    for plugin in &plugins {
        plugin.declare(&mut app)?;
    }

    crate::validate::validate(&app.core.surfaces)?;

    // 启动不替谁自动开场：内容格里没有一格是用户点开的，空着比乱开一个面板好。
    // `fallback_active` 只在活动条目被移除后兜底，不在启动时挑一个。

    gpui_kit::application()
        .with_assets(assets)
        .run(move |cx| {
            gpui_kit::init(cx);
            // 组件库自己的文案（翻页、提交、重试、上传…）走 rust_i18n，缺省是英文。
            // 语言只在这里定一次：跟随系统，系统没给或给的不是英文就按中文。
            // 各宿主不必再逐个改默认按钮的字。
            apply_locale();
            crate::theme::install(cx);

            for plugin in &plugins {
                if let Err(err) = plugin.mount(&mut app, cx) {
                    // 单插件装配失败降级：它的声明可能已生效，但不阻断整窗启动。
                    eprintln!("hullo: {err}");
                }
            }

            let options = window_options(&app.product_name);
            gpui_kit::open_window(options, cx, move |window, cx| {
                cx.new(|cx| crate::shell::Shell::new(app, window, cx))
            })
            .detach_and_log_err(cx);
        });

    Ok(())
}

/// 定一次界面语言：组件库的默认按钮（上一题/下一题/提交/重试/上传…）都从这一个
/// locale 取词，各宿主不必再逐个改字。
///
/// 取值顺序：`HULLO_LOCALE` → macOS 首选语言（`AppleLanguages`）→ `LANG` → 中文。
/// 不看 `LANG` 优先：桌面应用的 `LANG` 常停在安装时的 `en_US`，跟「系统语言是中文」
/// 的实际情况对不上，按钮就整排英文。
fn apply_locale() {
    let first = std::env::var("HULLO_LOCALE")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .or_else(system_preferred_language)
        .or_else(|| {
            std::env::var("LC_ALL")
                .or_else(|_| std::env::var("LANG"))
                .ok()
                .filter(|value| !value.trim().is_empty())
        })
        .unwrap_or_else(|| "zh-CN".to_string())
        .to_lowercase();
    let locale = if first.starts_with("zh") {
        "zh-CN"
    } else {
        "en"
    };
    gpui_kit::component::set_locale(locale);
}

/// macOS 的首选语言（第一条）：`defaults read -g AppleLanguages` 回的是
/// `( "zh-Hans-CN", "en-US" )` 这样的 plist 片段，取第一个引号里的串即可。
fn system_preferred_language() -> Option<String> {
    let out = std::process::Command::new("defaults")
        .args(["read", "-g", "AppleLanguages"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    text.split('"').nth(1).map(|value| value.to_string())
}

fn window_options(product_name: &str) -> WindowOptions {
    // 位置与尺寸可由 `HULLO_WINDOW_ORIGIN=x,y` / `HULLO_WINDOW_SIZE=w,h` 覆盖：
    // 多显示器、以及截图自测需要把窗口挪到没被别的窗口压住的地方时用。
    let (mut x, mut y) = (160., 120.);
    if let Ok(raw) = std::env::var("HULLO_WINDOW_ORIGIN") {
        let parts: Vec<f32> = raw
            .split(',')
            .filter_map(|value| value.trim().parse().ok())
            .collect();
        if parts.len() == 2 {
            x = parts[0];
            y = parts[1];
        }
    }
    let (mut width, mut height) = (1280., 840.);
    if let Ok(raw) = std::env::var("HULLO_WINDOW_SIZE") {
        let parts: Vec<f32> = raw
            .split(',')
            .filter_map(|value| value.trim().parse().ok())
            .collect();
        if parts.len() == 2 {
            width = parts[0];
            height = parts[1];
        }
    }
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds {
            origin: point(px(x), px(y)),
            size: size(px(width), px(height)),
        })),
        // 整窗开模糊：侧栏画半透明色、内容与详情画实色，于是只有侧栏透出毛玻璃。
        window_background: gpui_kit::WindowBackgroundAppearance::Blurred,
        titlebar: Some(gpui_kit::TitlebarOptions {
            title: Some(product_name.to_string().into()),
            // 隐藏系统标题栏，只保留交通灯；位置按壳的 48 拖动带对齐。
            appears_transparent: true,
            traffic_light_position: Some(Point::new(px(16.), px(18.))),
        }),
        ..Default::default()
    }
}

/// 装配期声明：设置面板一开场就打开（首启向导这类应用才需要）。
///
/// 缺省不开：壳缺省只给侧栏 + 内容两栏，设置面板由用户动作打开，
/// 运行期开合走 [`crate::ShellHost::open_settings`] / [`crate::ShellHost::close_settings`]。
/// `page` 给 `None` 时停在注册表第一页。
pub fn show_settings(app: &mut App, page: Option<crate::id::Id>) {
    if let Err(err) = app.core.open_settings(page) {
        eprintln!("hullo: {err}");
    }
}

/// 便利：把上一个活动条目换成新的。
pub fn activate(app: &mut App, id: impl Into<Id>) {
    app.core.surfaces.content.activate(id);
}

/// 便利：装配期就把某个详情预置为显示状态。
pub fn show_detail(app: &mut App, id: impl Into<Id>) {
    let id = id.into();
    if app.core.surfaces.detail.get(id.as_str()).is_some() {
        app.core.surfaces.detail.deck.open(id);
        // 打开不等于占满：占满是另一件事，由 expand_detail 单独决定。
    }
}

/// 装配期声明：详情一开场就停在占满档。
///
/// 与 [`show_detail`] 分工相同——装配期只写初始形态，运行期开合由
/// [`crate::ShellHost`] 那条路走。没有显示中的详情时该声明无效果。
pub fn expand_detail(app: &mut App) {
    if app.core.surfaces.detail.deck.displayed().is_some() {
        app.core.layout.detail_expanded = true;
    }
}

/// 供壳在装配完成后取用的一份服务表快照说明（诊断用）。
pub fn describe_services(app: &App) -> Vec<&'static str> {
    app.services.provided()
}

impl std::fmt::Debug for App {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("App")
            .field("surfaces", &self.core.surfaces)
            .field("services", &self.services)
            .field("plugins", &self.plugins.len())
            .finish()
    }
}

// 让 `ShellHost` 出现在本模块的类型约束里，避免未使用告警干扰读者。
const _: fn(&dyn ShellHost) = |_| {};
