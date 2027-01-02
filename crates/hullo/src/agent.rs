//! 运行期界面控制面的接入点（可选 feature `agent`）。
//!
//! 本模块不依赖任何具体的控制协议，只做两件事：
//!
//! 1. 把壳的声明与状态整理成协议无关的语义节点（[`AgentNode`]）与调用表（[`AgentInvoke`]）；
//! 2. 把壳级动作收敛成 [`crate::ShellHost`] 上的三个方法（`agent_snapshot` / `agent_click` /
//!    `agent_invoke`），插件再通过 [`AgentProvider`] 贡献自己的节点与调用。
//!
//! 协议适配（控制面服务、UI 线程排空、协议节点转换）放在独立 crate `hullo-agent`。
//!
//! # 节点 id 约定
//!
//! 各面的声明 id 只保证面内唯一，进语义树时统一加前缀，保证整棵树里 id 唯一：
//!
//! | 节点 | id |
//! |---|---|
//! | 窗口根 | `window` |
//! | 侧栏 | `sidebar` |
//! | 侧栏节 | `sidebar:section:<节 id>` |
//! | 侧栏行 | `sidebar:row:<行 id>` |
//! | 内容栏 | `content` |
//! | 内容条目 | `content:<条目 id>` |
//! | 详情栏 | `detail` |
//! | 已开详情 | `detail:<详情 id>` |
//! | 工具条 | `toolbar`，栏 `toolbar:content` / `toolbar:detail` |
//! | 工具条条目 | `toolbar:content:<条目 id>` / `toolbar:detail:<条目 id>` |
//! | 覆盖层 | `overlay` |
//! | 模态 / 横幅 | `overlay:modal:<id>` / `overlay:banner:<id>` |
//! | 抽屉 | `sheets`，层 `sheet:<抽屉 id>` |
//! | 浮窗 | `floaters`，窗 `floater:<id>` |
//! | 设置 | `settings`、`settings:pages`、`settings:page:<页 id>`、`settings:rows`、`settings:row:<行 id>` |
//!
//! 插件经 [`AgentProvider`] 贡献的节点直接挂在窗口根下，id 需自带前缀（如 `mail:compose`），
//! 不要占用上表前缀。

use crate::app::App;
use crate::host::ShellHost;
use crate::state::ShellCore;
use crate::surfaces::content::Placement;
use crate::surfaces::{RowKind, Slot, ToolbarSurface};
use gpui_kit::App as GpuiApp;
use std::cell::RefCell;
use std::rc::Rc;

/// 一个语义节点：稳定 id、角色、可读名、值与状态。
///
/// 结构对齐主流控制协议的语义树节点，但本身不带任何协议类型。
#[derive(Debug, Clone)]
pub struct AgentNode {
    pub id: String,
    /// 角色串（`window` / `navigation` / `list` / `button` / `page` / `dialog` / `note` / …）。
    pub role: String,
    /// 可读名，通常是界面上的可见文字。
    pub name: String,
    /// 当前值（行尾文字、文件路径、设置项说明等）。
    pub value: Option<String>,
    /// 状态串（`selected` / `active` / `displayed` / `expanded` / `top` / …）。
    pub states: Vec<String>,
    pub enabled: bool,
    pub visible: bool,
    pub children: Vec<AgentNode>,
}

impl AgentNode {
    pub fn new(
        id: impl Into<String>,
        role: impl Into<String>,
        name: impl Into<String>,
    ) -> Self {
        AgentNode {
            id: id.into(),
            role: role.into(),
            name: name.into(),
            value: None,
            states: Vec::new(),
            enabled: true,
            visible: true,
            children: Vec::new(),
        }
    }

    pub fn with_value(mut self, value: impl Into<String>) -> Self {
        self.value = Some(value.into());
        self
    }

    pub fn with_state(mut self, state: impl Into<String>) -> Self {
        self.states.push(state.into());
        self
    }

    pub fn with_enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn with_visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }

    pub fn with_child(mut self, child: AgentNode) -> Self {
        self.children.push(child);
        self
    }

    pub fn with_children(mut self, children: impl IntoIterator<Item = AgentNode>) -> Self {
        self.children.extend(children);
        self
    }
}

/// 一次调用对应用状态的副作用。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentEffect {
    Read,
    Write,
    Exit,
}

/// 调用参数在 JSON 里的顶层类型。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentArgType {
    String,
    Number,
    Integer,
    Bool,
    Object,
    Array,
    Any,
}

/// 一条调用声明的一个参数。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentArg {
    pub name: String,
    pub ty: AgentArgType,
    pub required: bool,
}

impl AgentArg {
    pub fn required(name: impl Into<String>, ty: AgentArgType) -> Self {
        AgentArg {
            name: name.into(),
            ty,
            required: true,
        }
    }

    pub fn optional(name: impl Into<String>, ty: AgentArgType) -> Self {
        AgentArg {
            name: name.into(),
            ty,
            required: false,
        }
    }
}

/// 一条可被控制面调用的具名动作。
#[derive(Debug, Clone)]
pub struct AgentInvoke {
    pub name: String,
    pub description: String,
    /// 副作用声明；空表按 Write 处理（失败关闭）。
    pub effects: Vec<AgentEffect>,
    pub args: Vec<AgentArg>,
    pub idempotent: bool,
}

impl AgentInvoke {
    pub fn new(name: impl Into<String>, description: impl Into<String>) -> Self {
        AgentInvoke {
            name: name.into(),
            description: description.into(),
            effects: Vec::new(),
            args: Vec::new(),
            idempotent: false,
        }
    }

    pub fn with_effects(mut self, effects: impl IntoIterator<Item = AgentEffect>) -> Self {
        self.effects = effects.into_iter().collect();
        self
    }

    pub fn with_arg(mut self, arg: AgentArg) -> Self {
        self.args.push(arg);
        self
    }

    pub fn with_idempotent(mut self) -> Self {
        self.idempotent = true;
        self
    }
}

/// 插件贡献给控制面的那一半：节点、调用表、点击与调用处理。
///
/// 插件在 `declare` 阶段用 [`App::agent_provider`] 注册。处理函数拿得到应用上下文，
/// 需要操作壳时从装配期拿到的意图服务槽（[`App::host_slot`]）发起意图。
pub trait AgentProvider: 'static {
    /// 贡献的语义节点，挂在窗口根下。
    fn nodes(&self) -> Vec<AgentNode> {
        Vec::new()
    }

    /// 贡献的调用表；名字带自己的前缀（如 `mail.compose`）。
    fn invokes(&self) -> Vec<AgentInvoke> {
        Vec::new()
    }

    /// 执行本插件声明的某条调用。
    fn invoke(
        &self,
        name: &str,
        args: &serde_json::Value,
        cx: &mut GpuiApp,
    ) -> Result<serde_json::Value, String> {
        let _ = (name, args, cx);
        Err(format!("unsupported_op: unknown invoke `{name}`"))
    }

    /// 点击本插件的某个节点。
    fn click(&self, id: &str, cx: &mut GpuiApp) -> Result<(), String> {
        let _ = (id, cx);
        Err(format!("unsupported_op: `{id}` is not clickable"))
    }
}

pub(crate) type AgentReadyHook =
    Box<dyn FnOnce(&mut GpuiApp, Rc<dyn ShellHost>, Rc<AgentRegistry>)>;

/// 控制面注册表：插件的 provider 与壳就绪回调。
///
/// 由 `App::new` 登记进服务表，壳创建完成后取走并调用就绪回调。
#[derive(Default)]
pub struct AgentRegistry {
    providers: RefCell<Vec<Rc<dyn AgentProvider>>>,
    ready: RefCell<Vec<AgentReadyHook>>,
}

impl AgentRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn provider(&self, provider: impl AgentProvider + 'static) {
        self.providers.borrow_mut().push(Rc::new(provider));
    }

    pub fn providers(&self) -> Vec<Rc<dyn AgentProvider>> {
        self.providers.borrow().clone()
    }

    /// 壳就绪时回调一次；回调里拿到意图服务与注册表。
    pub fn on_ready(
        &self,
        hook: impl FnOnce(&mut GpuiApp, Rc<dyn ShellHost>, Rc<AgentRegistry>) + 'static,
    ) {
        self.ready.borrow_mut().push(Box::new(hook));
    }

    pub(crate) fn take_ready(&self) -> Vec<AgentReadyHook> {
        std::mem::take(&mut *self.ready.borrow_mut())
    }
}

impl std::fmt::Debug for AgentRegistry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AgentRegistry")
            .field("providers", &self.providers.borrow().len())
            .field("ready", &self.ready.borrow().len())
            .finish()
    }
}

impl App {
    /// 控制面注册表（由 `App::new` 登记，恒存在）。
    pub fn agent_registry(&self) -> Rc<AgentRegistry> {
        self.services
            .require::<AgentRegistry>()
            .expect("AgentRegistry 由 App::new 登记，取不到说明服务表被清过")
    }

    /// 注册一个插件级控制面提供者。
    pub fn agent_provider(&mut self, provider: impl AgentProvider + 'static) {
        self.agent_registry().provider(provider);
    }

    /// 壳就绪（意图服务已可用）时回调一次；控制面在这里启动。
    pub fn on_agent_ready(
        &mut self,
        hook: impl FnOnce(&mut GpuiApp, Rc<dyn ShellHost>, Rc<AgentRegistry>) + 'static,
    ) {
        self.agent_registry().on_ready(hook);
    }
}

/// 壳自带的调用表。名字是稳定契约，不带前缀。
pub fn shell_invokes() -> Vec<AgentInvoke> {
    let write = || [AgentEffect::Write];
    vec![
        AgentInvoke::new(
            "nav.go",
            "点击侧栏导航行：切换选中项，并联动同名内容、同名详情或同名设置页",
        )
        .with_effects(write())
        .with_arg(AgentArg::required("id", AgentArgType::String)),
        AgentInvoke::new("content.activate", "切换内容栏到指定条目")
            .with_effects(write())
            .with_arg(AgentArg::required("id", AgentArgType::String)),
        AgentInvoke::new(
            "content.open_file",
            "按路径打开文件标签（view 只读预览 / edit 可编辑，缺省 view）并切到它；返回标签 id 与节点 id",
        )
        .with_effects(write())
        .with_arg(AgentArg::required("path", AgentArgType::String))
        .with_arg(AgentArg::optional("intent", AgentArgType::String)),
        AgentInvoke::new("content.close", "关闭一个内容条目或文件标签（给条目 id）")
            .with_effects(write())
            .with_arg(AgentArg::required("id", AgentArgType::String)),
        AgentInvoke::new("detail.open", "打开一个详情标签并切到它")
            .with_effects(write())
            .with_arg(AgentArg::required("id", AgentArgType::String)),
        AgentInvoke::new("detail.close", "关闭当前详情标签；给 id 时只关那一个")
            .with_effects(write())
            .with_arg(AgentArg::optional("id", AgentArgType::String)),
        AgentInvoke::new("detail.expand", "把详情撑开到占满档")
            .with_effects(write())
            .with_idempotent(),
        AgentInvoke::new("detail.collapse", "把详情收回到缺省宽")
            .with_effects(write())
            .with_idempotent(),
        AgentInvoke::new("settings.open", "打开设置面板；给 page 时同时翻到该页")
            .with_effects(write())
            .with_arg(AgentArg::optional("page", AgentArgType::String)),
        AgentInvoke::new("settings.close", "关闭设置面板")
            .with_effects(write())
            .with_idempotent(),
        AgentInvoke::new("settings.page", "翻到设置面板的指定页")
            .with_effects(write())
            .with_arg(AgentArg::required("id", AgentArgType::String)),
        AgentInvoke::new("sidebar.toggle_compact", "切换侧栏宽窄档（整栏与图标轨）")
            .with_effects(write()),
        AgentInvoke::new("sheet.close", "关闭最上层抽屉；给 id 时关闭该层及其上的层")
            .with_effects(write())
            .with_arg(AgentArg::optional("id", AgentArgType::String)),
    ]
}

/// 把壳当前状态整理成窗口根节点（含各 provider 贡献的节点）。
pub fn build_tree(core: &ShellCore, registry: Option<&AgentRegistry>) -> AgentNode {
    let product = if core.product_name.is_empty() {
        "hullo"
    } else {
        core.product_name.as_str()
    };
    let mut root = AgentNode::new("window", "window", product);
    if core.layout.sidebar_compact {
        root = root.with_state("sidebar_compact");
    }
    if core.layout.detail_expanded {
        root = root.with_state("detail_expanded");
    }
    if core.settings.open {
        root = root.with_state("settings_open");
    }

    root = root.with_child(sidebar_node(core));
    root = root.with_child(content_node(core));
    root = root.with_child(detail_node(core));
    root = root.with_child(toolbar_node(core));
    root = root.with_child(overlay_node(core));

    let sheets = core.surfaces.sheet.stack();
    if !sheets.is_empty() {
        let mut container = AgentNode::new("sheets", "group", "抽屉");
        let top = sheets.len() - 1;
        for (index, entry) in sheets.iter().enumerate() {
            let mut node = AgentNode::new(format!("sheet:{}", entry.id), "dialog", entry.title.clone());
            if index == top {
                node = node.with_state("top");
            }
            if !entry.show_header {
                node = node.with_state("headerless");
            }
            container = container.with_child(node);
        }
        root = root.with_child(container);
    }

    let floaters = core.surfaces.floater.items();
    if !floaters.is_empty() {
        let mut container = AgentNode::new("floaters", "group", "浮窗");
        for item in floaters {
            container = container.with_child(AgentNode::new(
                format!("floater:{}", item.id),
                "dialog",
                item.title.clone(),
            ));
        }
        root = root.with_child(container);
    }

    root = root.with_child(settings_node(core));

    if let Some(registry) = registry {
        for provider in registry.providers() {
            for node in provider.nodes() {
                root = root.with_child(node);
            }
        }
    }

    root
}

fn sidebar_node(core: &ShellCore) -> AgentNode {
    let sidebar = &core.surfaces.sidebar;
    let mut node = AgentNode::new(
        "sidebar",
        "navigation",
        sidebar.title.clone().unwrap_or_else(|| "侧栏".to_string()),
    );
    if core.layout.sidebar_compact {
        node = node.with_state("compact");
    }
    let selected = sidebar.selected().map(|id| id.as_str().to_string());
    let mut sections: Vec<&crate::surfaces::Section> = sidebar.sections.iter().collect();
    sections.sort_by_key(|section| section.order);
    for section in sections {
        let mut section_node = AgentNode::new(
            format!("sidebar:section:{}", section.id),
            "list",
            section
                .title
                .clone()
                .unwrap_or_else(|| section.id.as_str().to_string()),
        );
        let rows = section.rows();
        if rows.is_empty() {
            section_node = section_node.with_state("custom");
        }
        for row in rows {
            let mut row_node = AgentNode::new(
                format!("sidebar:row:{}", row.id),
                "button",
                row.label.clone(),
            );
            match row.kind {
                RowKind::Nav => {
                    if selected.as_deref() == Some(row.id.as_str()) {
                        row_node = row_node.with_state("selected");
                    }
                }
                RowKind::Action => {
                    row_node = row_node.with_state("action");
                }
            }
            if let Some(trailing) = &row.trailing {
                row_node = row_node.with_value(trailing.clone());
            }
            section_node = section_node.with_child(row_node);
        }
        node = node.with_child(section_node);
    }
    node
}

fn content_node(core: &ShellCore) -> AgentNode {
    let content = &core.surfaces.content;
    let active = content.active().map(|id| id.as_str().to_string());
    let mut node = AgentNode::new("content", "group", "内容");
    if content.is_overlay() {
        node = node.with_state("overlay");
    }
    for id in content.ids() {
        let Some(entry) = content.get(id.as_str()) else {
            continue;
        };
        let title = entry
            .title
            .clone()
            .unwrap_or_else(|| entry.id.as_str().to_string());
        let mut entry_node = AgentNode::new(format!("content:{}", entry.id), "page", title);
        if active.as_deref() == Some(entry.id.as_str()) {
            entry_node = entry_node.with_state("active");
        }
        if entry.is_file_tab() {
            entry_node = entry_node.with_state("file");
        }
        if entry.placement == Placement::Exclusive {
            entry_node = entry_node.with_state("exclusive");
        }
        if let Some(file) = &entry.file {
            entry_node = entry_node.with_value(file.display().to_string());
        }
        node = node.with_child(entry_node);
    }
    node
}

fn detail_node(core: &ShellCore) -> AgentNode {
    let detail = &core.surfaces.detail;
    let displayed = detail.deck.displayed().map(|id| id.as_str().to_string());
    let mut node = AgentNode::new("detail", "group", "详情")
        .with_visible(displayed.is_some())
        .with_state(if core.layout.detail_expanded {
            "expanded"
        } else {
            "collapsed"
        });
    if displayed.is_some() {
        node = node.with_state("open");
    }
    for entry in detail.opened() {
        let mut entry_node = AgentNode::new(
            format!("detail:{}", entry.id),
            "dialog",
            entry.title.clone(),
        );
        if displayed.as_deref() == Some(entry.id.as_str()) {
            entry_node = entry_node.with_state("displayed");
        }
        node = node.with_child(entry_node);
    }
    node
}

fn toolbar_node(core: &ShellCore) -> AgentNode {
    let toolbar = &core.surfaces.toolbar;
    let mut node = AgentNode::new("toolbar", "group", "工具条");

    let content_owner = core.surfaces.content.active().cloned();
    let mut content_bar = AgentNode::new("toolbar:content", "toolbar", "内容工具条");
    for entry in toolbar.visible_in(ToolbarSurface::Content, content_owner.as_ref()) {
        content_bar = content_bar.with_child(toolbar_entry_node("content", entry));
    }
    node = node.with_child(content_bar);

    let detail_owner = core.surfaces.detail.deck.displayed().cloned();
    let mut detail_bar = AgentNode::new("toolbar:detail", "toolbar", "详情工具条");
    for entry in toolbar.visible_in(ToolbarSurface::Detail, detail_owner.as_ref()) {
        detail_bar = detail_bar.with_child(toolbar_entry_node("detail", entry));
    }
    node = node.with_child(detail_bar);

    node
}

fn toolbar_entry_node(
    surface: &str,
    entry: &crate::surfaces::ToolbarEntry,
) -> AgentNode {
    let mut node = AgentNode::new(
        format!("toolbar:{surface}:{}", entry.id),
        "button",
        entry.id.as_str().to_string(),
    );
    node = node.with_state(match entry.slot {
        Slot::Leading => "leading",
        Slot::Trailing => "trailing",
    });
    node
}

fn overlay_node(core: &ShellCore) -> AgentNode {
    let overlay = &core.surfaces.overlay;
    let mut node = AgentNode::new("overlay", "group", "覆盖层");
    if let Some(modal) = overlay.active_modal() {
        node = node.with_child(
            AgentNode::new(
                format!("overlay:modal:{}", modal.id),
                "dialog",
                modal.id.as_str().to_string(),
            )
            .with_state("modal"),
        );
    }
    for banner in overlay.banners() {
        node = node.with_child(
            AgentNode::new(
                format!("overlay:banner:{}", banner.id),
                "note",
                banner.id.as_str().to_string(),
            )
            .with_state("banner"),
        );
    }
    node
}

fn settings_node(core: &ShellCore) -> AgentNode {
    let settings = &core.surfaces.settings;
    let current = core.settings_page();
    let mut node = AgentNode::new("settings", "dialog", "设置")
        .with_visible(core.settings.open)
        .with_state(if core.settings.open { "open" } else { "closed" });

    let mut pages = AgentNode::new("settings:pages", "list", "设置页");
    for page in settings.pages() {
        let mut page_node = AgentNode::new(
            format!("settings:page:{}", page.id),
            "button",
            page.title.clone(),
        );
        if current.as_ref() == Some(&page.id) {
            page_node = page_node.with_state("active");
        }
        pages = pages.with_child(page_node);
    }
    node = node.with_child(pages);

    let mut rows = AgentNode::new("settings:rows", "list", "设置项");
    if let Some(page) = current {
        for row in settings.rows_of(page.as_str()) {
            let mut row_node = AgentNode::new(
                format!("settings:row:{}", row.id),
                "listitem",
                row.title
                    .clone()
                    .unwrap_or_else(|| row.id.as_str().to_string()),
            );
            if let Some(description) = &row.description {
                row_node = row_node.with_value(description.clone());
            }
            rows = rows.with_child(row_node);
        }
    }
    node = node.with_child(rows);

    node
}
