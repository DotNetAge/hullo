use crate::app::{App as HulloApp, HostSlot};
use crate::error::ShellError;
use crate::host::ShellHost;
use crate::id::Id;
use crate::mediator::ServiceContext;
use crate::state::{IntentOutcome, ShellCore};
use crate::surfaces::chrome::{SheetEntry, Slot, ToolbarSurface};
use crate::surfaces::detail::WidthMode;
use crate::surfaces::sidebar::{Badge, RowKind};
use crate::ui;
use gpui_kit::assets::IconName;
use gpui_kit::component::dock::{
    BasePanel, DockArea, DockLayout, DockSkin, Panel as DockPanel, PanelEvent, panel_handle,
};
use gpui_kit::component::{
    ActiveTheme as _,
    button::{Button, ButtonVariants as _},
    h_flex, v_flex,
};
use gpui_kit::*;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

gpui_kit::actions!(hullo, [CloseTopSheet]);

/// 壳共享的运行期状态。
///
/// 三栏各自是独立实体（Dock 要求面板为实体），状态不能挂在某一栏上；
/// 因此放在 `Rc<RefCell<..>>` 里由三栏共读，写只发生在事件处理阶段。
pub(crate) struct UiState {
    pub core: ShellCore,
    pub detail_views: HashMap<Id, AnyView>,
    pub content_views: HashMap<Id, AnyView>,
}

pub(crate) type Shared = Rc<RefCell<UiState>>;

/// 壳：固定母版 + 编排状态 + Dock 布局。
pub struct Shell {
    state: Shared,
    services: ServiceContext,
    /// 视图侧持有的意图服务槽；壳在 Drop 时清空，避免悬空。
    host_slot: HostSlot,
    dock: Entity<DockArea>,
    sidebar: Entity<SidebarPanel>,
    content: Entity<ContentPanel>,
    detail: Entity<DetailPanel>,
    /// 当前 Dock 布局里侧栏所占的宽度；宽度档一变就重建一次中心布局。
    applied_sidebar_span: f32,
    /// 当前 Dock 布局里详情所占的宽度；占满与恢复也走同一条重建路径。
    applied_content_span: f32,
    applied_detail_span: f32,
    /// 已经建过实体的 Sheet 层（正文与可选底栏），按 id 复用，避免每帧重建丢状态。
    sheet_views: HashMap<Id, (AnyView, Option<AnyView>)>,
}

impl Shell {
    pub fn new(app: HulloApp, window: &mut Window, cx: &mut Context<Self>) -> Self {
        // Esc 关最上层 Sheet（栈式抽屉的退出键，快达真值：详情/编辑表单 Esc 逐层退出）。
        cx.bind_keys([gpui_kit::gpui::KeyBinding::new("escape", CloseTopSheet, None)]);
        let (core, services, host_slot) = app.into_parts();
        let state: Shared = Rc::new(RefCell::new(UiState {
            core,
            detail_views: HashMap::new(),
            content_views: HashMap::new(),
        }));

        let weak = cx.entity().downgrade();
        let sidebar = cx.new(|cx| SidebarPanel::new(state.clone(), weak.clone(), cx));
        let content = cx.new(|cx| ContentPanel::new(state.clone(), cx));
        let detail = cx.new(|cx| DetailPanel::new(state.clone(), weak.clone(), cx));

        let (dock, skin) = DockSkin::dock_area("hullo-main", Some(1), window, &mut *cx);
        // 母版不带 tab 条、不带关闭按钮。
        skin.set_close_button_visible(false, &mut *cx);
        skin.set_toggle_button_visible(false, &mut *cx);

        let (span, content_span, detail_span) = slots(&state.borrow().core);
        let layout = center_layout(
            &sidebar,
            &content,
            &detail,
            span,
            content_span,
            detail_span,
            cx,
        );
        dock.update(cx, |area, cx| {
            area.set_center(layout, window, cx);
            // 锁住的只是重排；分隔条拖宽仍然可用。
            area.set_locked(true, window, cx);
        });

        let host: Rc<dyn ShellHost> = Rc::new(HostHandle {
            shell: cx.entity().downgrade(),
        });
        if let Err(err) = services.provide_shell_host(host.clone()) {
            eprintln!("hullo: {err}");
        }
        // 槽与壳同时存在：视图在装配期拿到槽，壳建好后即可调用。
        *host_slot.borrow_mut() = Some(host);

        Shell {
            state,
            services,
            host_slot,
            dock,
            sidebar,
            content,
            detail,
            applied_sidebar_span: span,
            applied_content_span: content_span,
            applied_detail_span: detail_span,
            sheet_views: HashMap::new(),
        }
    }

    /// 按当前宽度档重建中心布局：侧栏收窄时它让出的宽度由内容栏接住；
    /// 详情占满主体时它吃掉内容栏那一整片，恢复时交还。
    fn rebuild_center(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (span, content_span, detail_span) = slots(&self.state.borrow().core);
        let layout = center_layout(
            &self.sidebar,
            &self.content,
            &self.detail,
            span,
            content_span,
            detail_span,
            cx,
        );
        self.applied_sidebar_span = span;
        self.applied_content_span = content_span;
        self.applied_detail_span = detail_span;
        self.dock.update(cx, |area, cx| {
            area.set_center(layout, window, cx);
        });
    }

    pub fn services(&self) -> &ServiceContext {
        &self.services
    }

    fn notify_all(&self, cx: &mut Context<Self>) {
        self.sidebar.update(cx, |_, cx| cx.notify());
        self.content.update(cx, |_, cx| cx.notify());
        self.detail.update(cx, |_, cx| cx.notify());
    }

    fn settle(&mut self, outcome: IntentOutcome, cx: &mut Context<Self>) {
        if outcome.changed {
            self.notify_all(cx);
        }
    }

    // ---- 意图（ShellHost 的落地实现） ----

    fn intent_open_detail(&mut self, id: Id, cx: &mut Context<Self>) -> Result<(), ShellError> {
        let outcome = self.state.borrow_mut().core.open_detail(id)?;
        self.settle(outcome, cx);
        Ok(())
    }

    fn intent_close_detail(&mut self, cx: &mut Context<Self>) -> Result<(), ShellError> {
        let outcome = self.state.borrow_mut().core.close_detail();
        self.settle(outcome, cx);
        Ok(())
    }

    fn intent_collapse_detail(&mut self, cx: &mut Context<Self>) -> Result<(), ShellError> {
        let outcome = self.state.borrow_mut().core.collapse_detail();
        let changed = outcome.changed;
        self.settle(outcome, cx);
        // 恢复缺省宽也是一档宽度切换。
        if changed {
            cx.notify();
        }
        Ok(())
    }

    fn intent_expand_detail(&mut self, cx: &mut Context<Self>) -> Result<(), ShellError> {
        let outcome = self.state.borrow_mut().core.expand_detail();
        let changed = outcome.changed;
        self.settle(outcome, cx);
        // 占满是一档宽度，中心布局得跟着重建一次。
        if changed {
            cx.notify();
        }
        Ok(())
    }

    /// 关掉某一层 Sheet 及其上面的层，并清掉对应的视图缓存。
    ///
    /// 意图是"已受理"：栈截断完、缓存清完、再通知重绘，才是"已生效"。
    /// 关掉最上层 Sheet（Esc 语义）：栈顶出栈 + 视图缓存清理。
    fn intent_close_sheet_top(&mut self, cx: &mut Context<Self>) {
        let top = self.state.borrow().core.surfaces.sheet.stack().last().map(|e| e.id.clone());
        if let Some(id) = top {
            self.intent_close_sheet(id, cx);
        }
    }

    fn intent_close_sheet(&mut self, id: Id, cx: &mut Context<Self>) {
        let closed = self.state.borrow_mut().core.surfaces.sheet.pop_id(id.as_str());
        if !closed {
            return;
        }
        let alive: std::collections::HashSet<Id> = self
            .state
            .borrow()
            .core
            .surfaces
            .sheet
            .stack()
            .iter()
            .map(|entry| entry.id.clone())
            .collect();
        self.sheet_views.retain(|key, _| alive.contains(key));
        cx.notify();
    }

    /// 压入一层 Sheet（fresh 语义）：同 id 已在栈中时旧层出栈、视图缓存清掉、新层重压——
    /// 单据详情/编辑表单每次打开都是全新实例，打开方负责回填真值。
    fn intent_open_sheet(&mut self, entry: SheetEntry, cx: &mut Context<Self>) {
        self.state.borrow_mut().core.surfaces.sheet.pop_id(entry.id.as_str());
        let id = self.state.borrow_mut().core.surfaces.sheet.push(entry);
        self.sheet_views.remove(&id);
        cx.notify();
    }

    fn intent_activate_content(&mut self, id: Id, cx: &mut Context<Self>) -> Result<(), ShellError> {
        let outcome = self.state.borrow_mut().core.activate_content(id)?;
        self.settle(outcome, cx);
        Ok(())
    }

    fn intent_toggle_sidebar_compact(&mut self, cx: &mut Context<Self>) {
        self.state
            .borrow_mut()
            .core
            .layout
            .toggle_sidebar_compact();
        self.notify_all(cx);
        // 宽度档变了，中心布局得跟着重建一次，而重建时机由 Shell 自己的 render 决定。
        cx.notify();
    }

    /// 点击导航行：切换选中，并联动同名内容与同名详情。
    ///
    /// 这是壳提供的一条便利规则，不是契约；需要更细的控制时用 `ShellHost`。
    fn on_nav_click(&mut self, id: Id, cx: &mut Context<Self>) {
        {
            let mut state = self.state.borrow_mut();
            let has_content = state.core.surfaces.content.get(id.as_str()).is_some();
            let has_detail = state.core.surfaces.detail.get(id.as_str()).is_some();
            state.core.surfaces.sidebar.select(id.clone());
            if has_content {
                state.core.activate_content(id.clone()).ok();
            }
            if has_detail {
                state.core.open_detail(id).ok();
            }
        }
        self.notify_all(cx);
    }
}

struct HostHandle {
    shell: WeakEntity<Shell>,
}

impl HostHandle {
    fn with_shell<R>(
        &self,
        cx: &mut gpui_kit::App,
        f: impl FnOnce(&mut Shell, &mut Context<Shell>) -> R,
    ) -> Result<R, ShellError> {
        self.shell.update(cx, f).map_err(|_| ShellError::ShellGone)
    }
}

/// 从栏内回调发起意图。
///
/// 栏是实体，回调发生时它正在被更新；壳执行意图后要广播刷新，会再次更新这一栏，
/// 同步调用就会撞上“实体正在被更新”。因此把整段意图推迟到本轮 effect 结束时执行：
/// 那时栏已从栈上退出，广播安全，意图语义也不变（仍是一次同步状态变更，只是晚一拍）。
fn deferred(
    shell: WeakEntity<Shell>,
    cx: &mut gpui_kit::App,
    f: impl FnOnce(&mut Shell, &mut Context<Shell>) + 'static,
) {
    cx.defer(move |cx| {
        if let Err(err) = shell.update(cx, |shell, cx| f(shell, cx)) {
            eprintln!("hullo: 壳已销毁，意图丢弃（{err}）");
        }
    });
}

impl ShellHost for HostHandle {
    fn open_detail(&self, id: Id, cx: &mut gpui_kit::App) -> Result<(), ShellError> {
        self.with_shell(cx, |shell, cx| shell.intent_open_detail(id, cx))?
    }

    fn close_detail(&self, cx: &mut gpui_kit::App) -> Result<(), ShellError> {
        self.with_shell(cx, |shell, cx| shell.intent_close_detail(cx))?
    }

    fn collapse_detail(&self, cx: &mut gpui_kit::App) -> Result<(), ShellError> {
        self.with_shell(cx, |shell, cx| shell.intent_collapse_detail(cx))?
    }

    fn expand_detail(&self, cx: &mut gpui_kit::App) -> Result<(), ShellError> {
        self.with_shell(cx, |shell, cx| shell.intent_expand_detail(cx))?
    }

    fn open_sheet(&self, entry: SheetEntry, cx: &mut gpui_kit::App) -> Result<(), ShellError> {
        deferred(self.shell.clone(), cx, move |shell, cx| {
            shell.intent_open_sheet(entry, cx);
        });
        Ok(())
    }

    fn close_sheet(&self, id: Id, cx: &mut gpui_kit::App) -> Result<(), ShellError> {
        deferred(self.shell.clone(), cx, move |shell, cx| {
            shell.intent_close_sheet(id, cx);
        });
        Ok(())
    }

    fn activate_content(&self, id: Id, cx: &mut gpui_kit::App) -> Result<(), ShellError> {
        self.with_shell(cx, |shell, cx| shell.intent_activate_content(id, cx))?
    }

    fn toggle_sidebar_compact(&self, cx: &mut gpui_kit::App) -> Result<(), ShellError> {
        self.with_shell(cx, |shell, cx| shell.intent_toggle_sidebar_compact(cx))
    }

    fn displayed_detail(&self, cx: &gpui_kit::App) -> Option<Id> {
        self.shell
            .read_with(cx, |shell, _| {
                shell.state.borrow().core.displayed_detail().cloned()
            })
            .ok()
            .flatten()
    }
}

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // 窗口宽是宽度仲裁的输入：占满档按“窗口宽减侧栏”算，不跟踪它就会用旧值算。
        let width = window.bounds().size.width.as_f32();
        let (span, content_span, detail_span) = {
            let mut st = self.state.borrow_mut();
            if (st.core.layout.window_width - width).abs() > 0.5 {
                st.core.layout.window_width = width;
            }
            slots(&st.core)
        };
        if (span - self.applied_sidebar_span).abs() > 0.5
            || (content_span - self.applied_content_span).abs() > 0.5
            || (detail_span - self.applied_detail_span).abs() > 0.5
        {
            // 布局要在窗口里改，而 render 只读窗口：推到本轮 effect 末尾再改。
            self.applied_sidebar_span = span;
            self.applied_content_span = content_span;
            self.applied_detail_span = detail_span;
            cx.defer_in(window, |this, window, cx| this.rebuild_center(window, cx));
        }
        let mut root = div().size_full().child(self.dock.clone())
            .on_action(cx.listener(|this, _: &CloseTopSheet, _, cx| {
                this.intent_close_sheet_top(cx);
            }));

        // Sheet 栈：自底向上铺满整窗，只有最上一层收命中。
        let layers: Vec<SheetEntry> = self
            .state
            .borrow()
            .core
            .surfaces
            .sheet
            .stack()
            .to_vec();
        let top_ix = layers.len().saturating_sub(1);
        for (ix, entry) in layers.iter().enumerate() {
            let (view, trail) = match self.sheet_views.get(&entry.id) {
                Some(cached) => cached.clone(),
                None => {
                    let view = entry.view.build(window, &mut *cx);
                    let trail = entry
                        .trail
                        .as_ref()
                        .map(|trail| trail.build(window, &mut *cx));
                    self.sheet_views
                        .insert(entry.id.clone(), (view.clone(), trail.clone()));
                    (view, trail)
                }
            };
            root = root.child(sheet_layer(entry, view, trail, ix == top_ix, cx));
        }

        root
    }
}

/// 一层 Sheet：标题条 + 内容区 + 可选底栏。非顶层整块不接命中，避免穿透点到下层。
fn sheet_layer(
    entry: &SheetEntry,
    view: AnyView,
    trail: Option<AnyView>,
    active: bool,
    cx: &mut Context<Shell>,
) -> AnyElement {
    let bg = cx.theme().background;
    let fg = cx.theme().foreground;
    let border = cx.theme().border;
    let id_for_close = entry.id.clone();

    let header = h_flex()
        .h(px(ui::SHEET_HEADER_HEIGHT))
        .flex_shrink_0()
        .px(px(ui::SIDEBAR_PAD_X))
        .items_center()
        .border_b(px(ui::DIVIDER))
        .border_color(border)
        .child(div().flex_1())
        .child(
            div()
                .text_sm()
                .font_weight(gpui_kit::FontWeight::MEDIUM)
                .text_color(fg)
                .child(entry.title.clone()),
        )
        .child(
            div()
                .flex_1()
                .flex()
                .justify_end()
                .child(
                    Button::new(format!("hullo-sheet-close-{}", entry.id.as_str()))
                        .ghost()
                        .icon(IconName::Close)
                        .on_click(cx.listener(move |this: &mut Shell, _, _, cx| {
                            this.intent_close_sheet(id_for_close.clone(), cx);
                        })),
                ),
        );

    let mut layer = v_flex()
        .size_full()
        .bg(bg)
        .child(header)
        .child(div().flex_1().min_h_0().child(view));
    if let Some(trail) = trail {
        layer = layer.child(
            div()
                .flex_shrink_0()
                .px(px(ui::SIDEBAR_PAD_X))
                .py(px(ui::RAIL_ZONE_HEIGHT / 4.))
                .border_t(px(ui::DIVIDER))
                .border_color(border)
                .child(trail),
        );
    }
    if !active {
        layer = layer.occlude();
    }
    // 铺满整窗：绝对定位 + 四边贴边，压在 Dock 之上。
    {
        let style = layer.style();
        style.position = Some(Position::Absolute);
        style.inset.top = Some(px(0.).into());
        style.inset.left = Some(px(0.).into());
        style.inset.right = Some(px(0.).into());
        style.inset.bottom = Some(px(0.).into());
    }
    layer.into_any_element()
}

/// 两个固定槽的当前目标宽。详情不显示时它的槽宽无所谓，给缺省档。
fn slots(core: &ShellCore) -> (f32, f32, f32) {
    let layout = &core.layout;
    let sidebar = layout.sidebar_span();
    let shown = core.displayed_detail().is_some();
    let detail = if shown {
        let mode = if layout.detail_expanded {
            WidthMode::MatchContent
        } else {
            WidthMode::Default
        };
        layout.resolve_detail_width(mode)
    } else {
        ui::DETAIL_WIDTH
    };
    // 三个槽都给显式宽：Dock 只对最后一个可见槽留伸缩，
    // 前面不收口的槽会把"指定宽"当 flex-basis 再抢一份剩余。
    if layout.detail_expanded && shown {
        // 占满：内容栏这一轮不参与布局，它那一格归详情。
        return (sidebar, 0.0, (layout.window_width - sidebar).max(0.0));
    }
    let taken = if shown { detail } else { 0.0 };
    let content = (layout.window_width - sidebar - taken).max(0.0);
    (sidebar, content, detail)
}

/// 母版的中心布局：侧栏给固定宽、内容吃剩余、详情给固定宽。
fn center_layout(
    sidebar: &Entity<SidebarPanel>,
    content: &Entity<ContentPanel>,
    detail: &Entity<DetailPanel>,
    sidebar_span: f32,
    content_span: f32,
    detail_span: f32,
    cx: &App,
) -> DockLayout {
    DockLayout::h_split()
        .child(
            DockLayout::tabs().panel_view(panel_handle(sidebar.clone()), cx),
            Some(px(sidebar_span)),
        )
        .child(
            DockLayout::tabs().panel_view(panel_handle(content.clone()), cx),
            Some(px(content_span)),
        )
        .child(
            DockLayout::tabs().panel_view(panel_handle(detail.clone()), cx),
            Some(px(detail_span)),
        )
}

impl Drop for Shell {
    fn drop(&mut self) {
        self.host_slot.borrow_mut().take();
    }
}

// ---------------------------------------------------------------------------
// 三栏面板
// ---------------------------------------------------------------------------

pub(crate) struct SidebarPanel {
    state: Shared,
    shell: WeakEntity<Shell>,
    focus: FocusHandle,
    /// 折叠态下鼠标是否停在标题区；停住时标题让位给展开按钮。
    rail_hover: bool,
}

impl SidebarPanel {
    fn new(state: Shared, shell: WeakEntity<Shell>, cx: &mut Context<Self>) -> Self {
        SidebarPanel {
            state,
            shell,
            rail_hover: false,
            focus: cx.focus_handle(),
        }
    }
}

impl EventEmitter<PanelEvent> for SidebarPanel {}
impl Focusable for SidebarPanel {
    fn focus_handle(&self, _: &gpui_kit::App) -> FocusHandle {
        self.focus.clone()
    }
}
impl BasePanel for SidebarPanel {
    fn panel_name(&self) -> &'static str {
        "hullo-sidebar"
    }
    fn closable(&self, _: &gpui_kit::App) -> bool {
        false
    }
    fn zoomable(&self, _: &gpui_kit::App) -> bool {
        false
    }
}
impl DockPanel for SidebarPanel {
    fn title(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
    fn title_bar(&self, _: &gpui_kit::App) -> bool {
        false
    }
    fn inner_padding(&self, _: &gpui_kit::App) -> bool {
        false
    }
}

impl Render for SidebarPanel {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let bg = cx.theme().sidebar;
        let border = cx.theme().sidebar_border;
        let muted = cx.theme().muted_foreground;
        let fg = cx.theme().sidebar_foreground;
        let accent = cx.theme().sidebar_accent;
        let primary = cx.theme().primary;

        let (selected, product, subtitle, sections, compact) = {
            let state = self.state.borrow();
            let sidebar = &state.core.surfaces.sidebar;
            let selected = sidebar.selected().cloned();
            let sections: Vec<SectionSnap> = sidebar
                .sorted()
                .into_iter()
                .map(|section| SectionSnap {
                    title: section.title.clone(),
                    icon: section.icon,
                    rows: section
                        .rows()
                        .iter()
                        .map(|row| RowSnap {
                            id: row.id.clone(),
                            label: row.label.clone(),
                            icon: row.icon,
                            kind: row.kind,
                            badge: row.badge.clone(),
                            trailing: row.trailing.clone(),
                        })
                        .collect(),
                })
                .collect();
            let product = sidebar.title.clone();
            let subtitle = sidebar.subtitle.clone();
            let compact = state.core.layout.sidebar_compact;
            (selected, product, subtitle, sections, compact)
        };

        // 顶行：左端是窗口交通灯的地盘，壳只在自己这一侧放工具按钮。
        // 折叠态这里不放按钮：整栏收到 100 宽后，右端按钮会顶到窗口交通灯上。
        // 折叠态的开关挪到下面的标题区，靠悬停换出来。
        let mut top = h_flex()
            .h(px(ui::TOPBAR_HEIGHT))
            .flex_shrink_0()
            .items_center()
            .gap_1();
        if !compact {
            top = top
                .justify_end()
                .pr(px(ui::SIDEBAR_PAD_X))
                .child(
                    Button::new("hullo-sidebar-compact")
                        .ghost()
                        .icon(IconName::PanelLeft)
                        .on_click(cx.listener(|this: &mut SidebarPanel, _, _, cx| {
                            deferred(this.shell.clone(), cx, |shell, cx| {
                                shell.intent_toggle_sidebar_compact(cx);
                            });
                        })),
                );
        }
        let top = top;

        // 标题块：主标题与副标题，左缘与条目图标同一列。
        // 折叠态下这块变成“标题 / 展开按钮”的交换区：两态各有自己的按钮位，谁也不挤交通灯。
        let mut title_block = v_flex()
            .flex_shrink_0()
            .pt(px(ui::TITLE_PAD_TOP))
            .pb(px(ui::TITLE_PAD_BOTTOM))
            .gap_1();
        if compact {
            let hover = self.rail_hover;
            let mut zone = v_flex()
                .id("hullo-rail-zone")
                .h(px(ui::RAIL_ZONE_HEIGHT))
                .w_full()
                .items_center()
                .justify_center()
                .rounded(px(ui::ROW_RADIUS))
                .cursor_pointer()
                .on_click(cx.listener(|this: &mut SidebarPanel, _, _, cx| {
                    deferred(this.shell.clone(), cx, |shell, cx| {
                        shell.intent_toggle_sidebar_compact(cx);
                    });
                }))
                .on_hover(cx.listener(
                    |this: &mut SidebarPanel, hovered: &bool, _window, cx| {
                        if this.rail_hover != *hovered {
                            this.rail_hover = *hovered;
                            cx.notify();
                        }
                    },
                ));
            let face: AnyElement = if hover {
                zone = zone.bg(accent);
                div()
                    .size(px(ui::ICON_SIZE))
                    .text_color(fg)
                    .child(IconName::PanelLeft)
                    .into_any_element()
            } else {
                div()
                    .text_lg()
                    .font_weight(gpui_kit::FontWeight::BOLD)
                    .text_color(fg)
                    .child(product.clone().unwrap_or_default())
                    .into_any_element()
            };
            title_block = title_block.child(zone.child(face));
        } else {
            title_block = title_block.px(px(ui::SIDEBAR_PAD_X + ui::ROW_PAD_X));
            if let Some(product) = product {
                title_block = title_block.child(
                    div()
                        .text_lg()
                        .font_weight(gpui_kit::FontWeight::BOLD)
                        .text_color(fg)
                        .child(product),
                );
                if let Some(subtitle) = subtitle {
                    title_block = title_block
                        .child(div().text_xs().text_color(muted).child(subtitle));
                }
            }
        }

        let mut body = v_flex().flex_1().min_h_0().pt(px(ui::SIDEBAR_PAD_TOP));
        for section in sections {
            // 带图标的分组是一个可读的标题行；不带图标的只是一行小字标签。
            if !compact {
                if let Some(icon) = section.icon {
                    body = body.child(
                        h_flex()
                            .h(px(ui::ROW_HEIGHT))
                            .mx(px(ui::SIDEBAR_PAD_X))
                            .mt(px(ui::SECTION_TITLE_TOP))
                            .mb(px(ui::SECTION_TITLE_BOTTOM))
                            .px(px(ui::ROW_PAD_X))
                            .gap(px(ui::ICON_GAP))
                            .items_center()
                            .text_sm()
                            .font_weight(gpui_kit::FontWeight::MEDIUM)
                            .text_color(fg)
                            .child(
                                div()
                                    .w(px(ui::ICON_SIZE))
                                    .flex_shrink_0()
                                    .text_color(muted)
                                    .child(icon),
                            )
                            .child(div().flex_1().min_w_0().child(section_title(section.title))),
                    );
                } else if let Some(title) = section.title {
                    body = body.child(
                        div()
                            .px(px(ui::SIDEBAR_PAD_X + ui::ROW_PAD_X))
                            .mt(px(ui::SECTION_TITLE_TOP))
                            .mb(px(ui::SECTION_TITLE_BOTTOM))
                            .text_xs()
                            .text_color(muted)
                            .child(title),
                    );
                }
            }
            let indent = if section.icon.is_some() {
                px(ui::INDENT_STEP)
            } else {
                px(0.)
            };
            for row in section.rows {
                let is_selected = selected.as_ref().is_some_and(|s| *s == row.id);
                let mut item = h_flex()
                    .id(format!("hullo-row-{}", row.id))
                    .h(px(ui::ROW_HEIGHT))
                    .gap(px(ui::ICON_GAP))
                    .items_center()
                    .rounded(px(ui::ROW_RADIUS))
                    .cursor_pointer()
                    .text_sm()
                    .text_color(if is_selected { fg } else { fg });
                if compact {
                    item = item.justify_center().mx(px(ui::SIDEBAR_PAD_X));
                } else {
                    item = item
                        .mx(px(ui::SIDEBAR_PAD_X))
                        .px(px(ui::ROW_PAD_X))
                        .pl(px(ui::ROW_PAD_X) + indent);
                }
                if is_selected {
                    item = item
                        .bg(accent)
                        .font_weight(gpui_kit::FontWeight::MEDIUM);
                }
                if let Some(icon) = row.icon {
                    item = item.child(
                        div()
                            .w(px(ui::ICON_SIZE))
                            .flex_shrink_0()
                            .text_color(if is_selected { fg } else { muted })
                            .child(icon),
                    );
                }
                if !compact {
                    item = item.child(div().flex_1().min_w_0().child(row.label));
                    match row.badge {
                        Some(Badge::Dot) => {
                            item = item.child(div().size(px(6.)).rounded_full().bg(primary));
                        }
                        Some(Badge::Count(count)) => {
                            item = item.child(
                                div()
                                    .text_xs()
                                    .text_color(muted)
                                    .child(count.to_string()),
                            );
                        }
                        None => {
                            if let Some(trailing) = row.trailing {
                                item = item
                                    .child(div().text_xs().text_color(muted).child(trailing));
                            }
                        }
                    }
                }
                let click_id = row.id.clone();
                let kind = row.kind;
                let shell = self.shell.clone();
                body = body.child(item.on_click(cx.listener(
                    move |_this: &mut SidebarPanel, _, _, cx| {
                        if kind == RowKind::Action {
                            return;
                        }
                        let click_id = click_id.clone();
                        deferred(shell.clone(), cx, move |shell, cx| {
                            shell.on_nav_click(click_id, cx);
                        });
                    },
                )));
            }
        }

        // 侧栏底色半透明：底下是窗口级的背景模糊，于是得到 macOS 的毛玻璃观感。
        // 内容与详情画实色，毛玻璃只出现在侧栏。
        v_flex()
            .size_full()
            .bg(bg.opacity(ui::SIDEBAR_GLASS_ALPHA))
            .border_r(px(ui::DIVIDER))
            .border_color(border)
            .child(top)
            .child(title_block)
            .child(body)
    }
}

/// 分组标题为空时给一个占位，避免标题行塌成零宽。
fn section_title(title: Option<String>) -> String {
    title.unwrap_or_default()
}

/// 渲染前从注册表抄出来的行快照：渲染期间不再借状态。
struct RowSnap {
    id: Id,
    label: String,
    icon: Option<IconName>,
    kind: RowKind,
    badge: Option<Badge>,
    trailing: Option<String>,
}

/// 渲染前从注册表抄出来的节快照。
struct SectionSnap {
    title: Option<String>,
    icon: Option<IconName>,
    rows: Vec<RowSnap>,
}

/// 内容栏。它没有可关闭的入口，也不发起意图，所以不持壳的句柄。
pub(crate) struct ContentPanel {
    state: Shared,
    focus: FocusHandle,
}

impl ContentPanel {
    fn new(state: Shared, cx: &mut Context<Self>) -> Self {
        ContentPanel {
            state,
            focus: cx.focus_handle(),
        }
    }
}

impl EventEmitter<PanelEvent> for ContentPanel {}
impl Focusable for ContentPanel {
    fn focus_handle(&self, _: &gpui_kit::App) -> FocusHandle {
        self.focus.clone()
    }
}
impl BasePanel for ContentPanel {
    fn panel_name(&self) -> &'static str {
        "hullo-content"
    }
    /// 详情占满时内容栏整体让位。
    ///
    /// 这不是“关闭”：面板实体、活动条目、视图状态全都保留，只是不再参与这一轮的
    /// 布局——否则 Dock 面板最窄 100 的那条缝会一直留在详情左边，占满就永远差一截。
    fn visible(&self, _: &gpui_kit::App) -> bool {
        !self.state.borrow().core.layout.detail_expanded
    }
    fn closable(&self, _: &gpui_kit::App) -> bool {
        false
    }
    fn zoomable(&self, _: &gpui_kit::App) -> bool {
        false
    }
}
impl DockPanel for ContentPanel {
    fn title(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
    fn title_bar(&self, _: &gpui_kit::App) -> bool {
        false
    }
    fn inner_padding(&self, _: &gpui_kit::App) -> bool {
        false
    }
}

impl Render for ContentPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let border = cx.theme().border;
        let muted = cx.theme().muted_foreground;

        let (active, title, tool_views) = {
            let state = self.state.borrow();
            let active = state.core.surfaces.content.active().cloned();
            let title = active
                .as_ref()
                .and_then(|id| state.core.surfaces.content.get(id.as_str()))
                .and_then(|entry| entry.title.clone())
                .unwrap_or_default();
            let tools: Vec<crate::view::View> = active
                .as_ref()
                .map(|id| {
                    state
                        .core
                        .surfaces
                        .toolbar
                        .visible_in(ToolbarSurface::Content, Some(id))
                        .into_iter()
                        .filter(|entry| entry.slot == Slot::Trailing)
                        .map(|entry| entry.view.clone())
                        .collect()
                })
                .unwrap_or_default();
            (active, title, tools)
        };

        // 活动条目首次出现时创建实体；之后复用，切回来还是原样。
        if let Some(id) = &active {
            let needs_build = !self.state.borrow().content_views.contains_key(id);
            if needs_build {
                let view = self
                    .state
                    .borrow()
                    .core
                    .surfaces
                    .content
                    .get(id.as_str())
                    .map(|entry| entry.view.clone());
                if let Some(view) = view {
                    let built = view.build(window, &mut *cx);
                    self.state.borrow_mut().content_views.insert(id.clone(), built);
                }
            }
        }

        let built: Option<AnyView> = active
            .as_ref()
            .and_then(|id| self.state.borrow().content_views.get(id).cloned());
        let tools: Vec<AnyElement> = tool_views
            .into_iter()
            .map(|view| view.build(window, &mut *cx).into_any_element())
            .collect();

        let mut head = h_flex()
            .h(px(ui::HEADER_HEIGHT))
            .flex_shrink_0()
            .px_3()
            .gap_2()
            .items_center()
            .border_b(px(ui::DIVIDER))
            .border_color(border)
            .child(div().text_sm().child(title))
            .child(div().flex_1());
        for tool in tools {
            head = head.child(tool);
        }

        let body: AnyElement = match built {
            Some(view) => view.into_any_element(),
            None => div()
                .size_full()
                .items_center()
                .justify_center()
                .text_sm()
                .text_color(muted)
                .child("没有可显示的内容")
                .into_any_element(),
        };

        v_flex()
            .size_full()
            .bg(cx.theme().background)
            .child(head)
            .child(div().flex_1().min_h_0().child(body))
    }
}

pub(crate) struct DetailPanel {
    state: Shared,
    shell: WeakEntity<Shell>,
    focus: FocusHandle,
}

impl DetailPanel {
    fn new(state: Shared, shell: WeakEntity<Shell>, cx: &mut Context<Self>) -> Self {
        DetailPanel {
            state,
            shell,
            focus: cx.focus_handle(),
        }
    }
}

impl EventEmitter<PanelEvent> for DetailPanel {}
impl Focusable for DetailPanel {
    fn focus_handle(&self, _: &gpui_kit::App) -> FocusHandle {
        self.focus.clone()
    }
}
impl BasePanel for DetailPanel {
    fn panel_name(&self) -> &'static str {
        "hullo-detail"
    }
    fn visible(&self, _: &gpui_kit::App) -> bool {
        // 有没有由显示位决定；占多大由宽度档决定。把显隐也绑到展开上，
        // 就会让"打开详情"变成"详情消失"——两件事必须分开。
        self.state.borrow().core.displayed_detail().is_some()
    }
    fn closable(&self, _: &gpui_kit::App) -> bool {
        false
    }
    fn zoomable(&self, _: &gpui_kit::App) -> bool {
        false
    }
}
impl DockPanel for DetailPanel {
    fn title(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
    fn title_bar(&self, _: &gpui_kit::App) -> bool {
        false
    }
    fn inner_padding(&self, _: &gpui_kit::App) -> bool {
        false
    }
}

impl Render for DetailPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let border = cx.theme().border;
        let bg = cx.theme().background;

        let Some(displayed) = self.state.borrow().core.displayed_detail().cloned() else {
            return div().size_full().bg(bg).into_any_element();
        };

        let (title, icon, tool_views) = {
            let state = self.state.borrow();
            let (title, icon) = state
                .core
                .surfaces
                .detail
                .get(displayed.as_str())
                .map(|entry| (entry.title.clone(), entry.icon))
                .unwrap_or_default();
            let tools: Vec<crate::view::View> = state
                .core
                .surfaces
                .toolbar
                .visible_in(ToolbarSurface::Detail, Some(&displayed))
                .into_iter()
                .filter(|entry| entry.slot == Slot::Trailing)
                .map(|entry| entry.view.clone())
                .collect();
            (title, icon, tools)
        };

        if !self.state.borrow().detail_views.contains_key(&displayed) {
            let view = self
                .state
                .borrow()
                .core
                .surfaces
                .detail
                .get(displayed.as_str())
                .map(|entry| entry.view.clone());
            if let Some(view) = view {
                let built = view.build(window, &mut *cx);
                self.state
                    .borrow_mut()
                    .detail_views
                    .insert(displayed.clone(), built);
            }
        }

        let built: Option<AnyView> = self
            .state
            .borrow()
            .detail_views
            .get(&displayed)
            .cloned();
        let tools: Vec<AnyElement> = tool_views
            .into_iter()
            .map(|view| view.build(window, &mut *cx).into_any_element())
            .collect();

        let mut head = h_flex()
            .h(px(ui::HEADER_HEIGHT))
            .flex_shrink_0()
            .px_3()
            .gap_2()
            .items_center()
            .border_b(px(ui::DIVIDER))
            .border_color(border);
        if let Some(icon) = icon {
            head = head.child(icon);
        }
        head = head.child(div().text_sm().child(title)).child(div().flex_1());
        for tool in tools {
            head = head.child(tool);
        }
        let expanded = self.state.borrow().core.layout.detail_expanded;
        head = head.child(
            Button::new("hullo-expand-detail")
                .ghost()
                .icon(if expanded {
                    IconName::PanelRight
                } else {
                    IconName::PanelRightOpen
                })
                .on_click(cx.listener(|this: &mut DetailPanel, _, _, cx| {
                    let expanded = this.state.borrow().core.layout.detail_expanded;
                    deferred(this.shell.clone(), cx, move |shell, cx| {
                        let result = if expanded {
                            shell.intent_collapse_detail(cx)
                        } else {
                            shell.intent_expand_detail(cx)
                        };
                        if let Err(err) = result {
                            eprintln!("hullo: 切换占满失败（{err}）");
                        }
                    });
                })),
        );
        head = head.child(
            Button::new("hullo-close-detail")
                .ghost()
                .icon(IconName::Close)
                .on_click(cx.listener(|this: &mut DetailPanel, _, _, cx| {
                    deferred(this.shell.clone(), cx, |shell, cx| {
                        if let Err(err) = shell.intent_close_detail(cx) {
                            eprintln!("hullo: 关闭详情失败（{err}）");
                        }
                    });
                })),
        );

        let body: AnyElement = match built {
            Some(view) => view.into_any_element(),
            None => div().size_full().into_any_element(),
        };

        v_flex()
            .size_full()
            .bg(bg)
            .border_l(px(ui::DIVIDER))
            .border_color(border)
            .child(head)
            .child(div().flex_1().min_h_0().child(body))
            .into_any_element()
    }
}
