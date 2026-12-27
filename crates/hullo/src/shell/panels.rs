use super::{Shell, Shared, deferred};
use crate::id::Id;
use crate::surfaces::chrome::{Slot, ToolbarSurface};
use crate::surfaces::sidebar::{Badge, RowKind};
use crate::ui;
use gpui_kit::assets::IconName;
use gpui_kit::component::dock::{BasePanel, Panel as DockPanel, PanelEvent};
use gpui_kit::component::{
    ActiveTheme as _,
    button::{Button, ButtonVariants as _},
    h_flex, v_flex,
};
use gpui_kit::*;
use std::collections::HashSet;

// ---------------------------------------------------------------------------
// 三栏面板
// ---------------------------------------------------------------------------

pub(crate) struct SidebarPanel {
    state: Shared,
    shell: WeakEntity<Shell>,
    focus: FocusHandle,
    /// 折叠态下鼠标是否停在标题区；停住时标题让位给展开按钮。
    rail_hover: bool,
    /// 已折叠分组的 id 集合；点击分组标题行切换，只影响行的显隐。
    collapsed_sections: HashSet<Id>,
}

impl SidebarPanel {
    pub(super) fn new(state: Shared, shell: WeakEntity<Shell>, cx: &mut Context<Self>) -> Self {
        SidebarPanel {
            state,
            shell,
            rail_hover: false,
            collapsed_sections: HashSet::new(),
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
                    id: section.id.clone(),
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

        let mut body = v_flex()
            .id("hullo-sidebar-body")
            .flex_1()
            .min_h_0()
            .pt(px(ui::SIDEBAR_PAD_TOP))
            .overflow_y_scroll();
        for section in sections {
            // 折叠只影响行显隐：标题行始终可见（点击展开），轨模式无折叠概念。
            let section_collapsed = !compact && self.collapsed_sections.contains(&section.id);
            // 带图标的分组是一个可读的标题行；不带图标的只是一行小字标签。
            if !compact {
                if let Some(icon) = section.icon {
                    let section_id = section.id.clone();
                    let collapsed = self.collapsed_sections.contains(&section.id);
                    body = body.child(
                        h_flex()
                            .id(format!("hullo-section-{}", section.id))
                            .cursor_pointer()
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
                            .child(div().flex_1().min_w_0().child(section_title(section.title)))
                            .child(
                                div()
                                    .w(px(ui::ICON_SIZE))
                                    .flex_shrink_0()
                                    .text_color(muted)
                                    .child(if collapsed {
                                        IconName::ChevronRight
                                    } else {
                                        IconName::ChevronDown
                                    }),
                            )
                            .on_click(cx.listener(move |this: &mut SidebarPanel, _, _, cx| {
                                if !this.collapsed_sections.remove(&section_id) {
                                    this.collapsed_sections.insert(section_id.clone());
                                }
                                cx.notify();
                            })),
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
                if section_collapsed {
                    continue;
                }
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
    id: Id,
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
    pub(super) fn new(state: Shared, cx: &mut Context<Self>) -> Self {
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
    pub(super) fn new(state: Shared, shell: WeakEntity<Shell>, cx: &mut Context<Self>) -> Self {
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
