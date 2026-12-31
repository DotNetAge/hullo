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
    Sizable as _,
    h_flex, v_flex,
};
use gpui::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::collections::{HashMap, HashSet};

mod header;

use self::header::PanelHeader;

// ---------------------------------------------------------------------------
// 三栏面板
// ---------------------------------------------------------------------------

pub(crate) struct SidebarPanel {
    state: Shared,
    shell: WeakEntity<Shell>,
    focus: FocusHandle,
    /// 折叠态下鼠标是否停在标题区；停住时标题让位给展开按钮。
    rail_hover: bool,
    /// 已折叠分组的 id 集合；点击节头切换，只影响行的显隐。
    collapsed_sections: HashSet<Id>,
    /// 正在收放的分组：起点高度、目标高度、起始时刻。渲染时按经过时间插值，
    /// 并主动要下一帧——`with_animation` 挂在这棵每帧重建的树上只会一直停在第 0 帧。
    section_fx: HashMap<Id, SectionFx>,
    /// 鼠标停在哪个节头上；展开态的折叠箭头只在悬停时出现，靠它决定画不画。
    hovered_section: Option<Id>,
    /// 每种分组上一次切换的时刻，用来挡掉动画未走完的重入点击。
    section_toggled_at: HashMap<Id, std::time::Instant>,
}

impl SidebarPanel {
    pub(super) fn new(state: Shared, shell: WeakEntity<Shell>, cx: &mut Context<Self>) -> Self {
        SidebarPanel {
            state,
            shell,
            rail_hover: false,
            collapsed_sections: HashSet::new(),
            section_fx: HashMap::new(),
            hovered_section: None,
            section_toggled_at: HashMap::new(),
            focus: cx.focus_handle(),
        }
    }
}

/// 一段分组收放动画的账：从多高走到多高、什么时候开始的。
struct SectionFx {
    from: f32,
    to: f32,
    start: std::time::Instant,
}

impl SectionFx {
    fn progress(&self) -> f32 {
        (self.start.elapsed().as_secs_f32() / ui::SECTION_ANIM.as_secs_f32()).clamp(0., 1.)
    }

    /// 此刻应该画多高。
    fn current(&self) -> f32 {
        self.from + (self.to - self.from) * ui::ease_out_quad(self.progress())
    }
}

impl SidebarPanel {
    /// 这一节此刻的正文高度：没在收放就是终值，在收放就按经过时间给插值并要下一帧。
    fn section_height(
        &mut self,
        id: &Id,
        collapsed: bool,
        full: f32,
        compact: bool,
        window: &mut Window,
    ) -> f32 {
        let target = if compact || collapsed { 0. } else { full };
        let Some(fx) = self.section_fx.get(id) else {
            return target;
        };
        if fx.progress() >= 1. {
            let end = fx.to;
            self.section_fx.remove(id);
            return end;
        }
        window.request_animation_frame();
        fx.current()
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
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let bg = cx.theme().sidebar;
        let border = cx.theme().sidebar_border;
        let muted = cx.theme().muted_foreground;
        let fg = cx.theme().sidebar_foreground;
        let accent = cx.theme().sidebar_accent;
        let primary = cx.theme().primary;

        let (selected, product, subtitle, sections, compact, host_content, footer, footer_content) = {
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
                    custom: match &section.body {
                        crate::surfaces::SectionBody::Custom(view) => Some(view.clone()),
                        crate::surfaces::SectionBody::Rows(_) => None,
                    },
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
            let host_content = sidebar.content.clone();
            let footer = sidebar.footer.clone();
            let footer_content = sidebar.footer_content.clone();
            (
                selected,
                product,
                subtitle,
                sections,
                compact,
                host_content,
                footer,
                footer_content,
            )
        };

        // 整栏交给宿主时：区域（底色、玻璃、分隔线、顶行、标题块）归壳，
        // 顶行以下画什么归宿主；宿主拿 `SidebarRegion` 的 compact / selected 决定自己的折叠与选中态。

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
        if let Some(content) = &host_content {
            let region = crate::surfaces::SidebarRegion {
                compact,
                selected: selected.clone(),
            };
            body = body.child(content.build(&region, window, cx));
        } else {
        // 上一节是否收起：收起后它只占一行标题，下一节按展开留白接上去就是一片空档。
        let mut prev_collapsed = false;
        for section in sections {
            // 这一节的正文满高：行表按行高算，自定义正文高度由内容决定（收放不做插值）。
            let full = section.rows.len() as f32 * ui::ROW_HEIGHT;
            let section_collapsed = !compact && self.collapsed_sections.contains(&section.id);
            let prev_was_collapsed = std::mem::replace(&mut prev_collapsed, section_collapsed);
            // 折叠只影响行显隐：节头始终可见（点它展开），轨模式无节头也无折叠。
            // 两种密度用同一个节头：带图标的是「图标 + 标题行」，不带的是一行小字标签。
            // 两者都可折叠；点它只切本组显隐，不导航、不改选中项。
            if !compact && (section.icon.is_some() || section.title.is_some()) {
                let section_id = section.id.clone();
                let hover_id = section_id.clone();
                let click_id = section_id.clone();
                let click_full = full;
                let collapsed = section_collapsed;
                let hovered = self.hovered_section.as_ref() == Some(&section.id);
                let mut head = h_flex()
                    .id(format!("hullo-section-{}", section.id))
                    .cursor_pointer()
                    .mx(px(ui::SIDEBAR_PAD_X))
                    // 本组收起或上一组收起时都只剩标题相接，留白收一档；
                    // 两边都展开才用常规留白，分组之间才有呼吸。
                    .mt(px(if collapsed || prev_was_collapsed {
                        ui::SECTION_TITLE_TOP_COLLAPSED
                    } else {
                        ui::SECTION_TITLE_TOP
                    }))
                    .mb(px(if collapsed {
                        0.
                    } else {
                        ui::SECTION_TITLE_BOTTOM
                    }))
                    .px(px(ui::ROW_PAD_X))
                    .gap(px(ui::ICON_GAP))
                    .items_center();
                if section.icon.is_some() {
                    head = head
                        .h(px(ui::ROW_HEIGHT))
                        .text_sm()
                        .font_weight(gpui_kit::FontWeight::MEDIUM)
                        .text_color(fg);
                    if let Some(icon) = section.icon {
                        head = head.child(
                            div()
                                .w(px(ui::ICON_SIZE))
                                .flex_shrink_0()
                                .text_color(muted)
                                .child(icon),
                        );
                    }
                } else {
                    head = head
                        .py(px(ui::SECTION_LABEL_PAD_Y))
                        .text_xs()
                        .text_color(muted);
                }
                head = head.child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(section.title.clone().unwrap_or_default()),
                );
                // 折叠指示：折叠时必显，展开时只在悬停出现；格子常驻，
                // 否则悬停瞬间标题可用宽会变、文字会跳。
                let glyph = if collapsed {
                    Some(IconName::ChevronRight)
                } else if hovered {
                    Some(IconName::ChevronDown)
                } else {
                    None
                };
                body = body.child(
                    head.child(
                        div()
                            .w(px(ui::ICON_SIZE))
                            .flex_shrink_0()
                            .text_color(muted)
                            .children(glyph),
                    )
                    .on_hover(cx.listener(move |this: &mut SidebarPanel, hovered: &bool, _, cx| {
                        // 只清自己那一格：鼠标从 A 移到 B 时，两栏的进出事件次序不定，
                        // 若无条件清空，A 的离开会把 B 的悬停状态抹掉。
                        let next = if *hovered {
                            Some(hover_id.clone())
                        } else if this.hovered_section.as_ref() == Some(&hover_id) {
                            None
                        } else {
                            this.hovered_section.clone()
                        };
                        if this.hovered_section != next {
                            this.hovered_section = next;
                            cx.notify();
                        }
                    }))
                    .on_click(cx.listener(move |this: &mut SidebarPanel, _, _, cx| {
                        // 上一段收展还没走完就再点，动画按 id 换代是从 delta 0 重算，
                        // 高度会从当前位置跳到极值再走。180ms 内直接不理会这一击，
                        // 视觉上只是“点击稍慢一拍”，不会有跳变。
                        let now = std::time::Instant::now();
                        if let Some(at) = this.section_toggled_at.get(&click_id) {
                            if now.duration_since(*at) < ui::SECTION_ANIM {
                                return;
                            }
                        }
                        this.section_toggled_at.insert(click_id.clone(), now);
                        if !this.collapsed_sections.remove(&click_id) {
                            this.collapsed_sections.insert(click_id.clone());
                        }
                        // 自定义正文高度不由我们算，收放直接切，不插值。
                        if click_full <= 0. {
                            cx.notify();
                            return;
                        }
                        // 记一笔起点：当前显示多高就从多高开始，中途再点也不会跳。
                        let now_collapsed = this.collapsed_sections.contains(&click_id);
                        let from = this
                            .section_fx
                            .get(&click_id)
                            .map(|fx| fx.current())
                            .unwrap_or(if now_collapsed { 0. } else { click_full });
                        this.section_fx.insert(
                            click_id.clone(),
                            SectionFx {
                                from,
                                to: if now_collapsed { 0. } else { click_full },
                                start: now,
                            },
                        );
                        cx.notify();
                    })),
                );
            }
            // 整节自定义：节头照旧，主体交给插件；实体按节 id 复用（每帧重建会丢点击）。
            if let Some(custom) = &section.custom {
                let id = section.id.clone();
                let built = {
                    let cached = { self.state.borrow().section_views.get(&id).cloned() };
                    match cached {
                        Some(built) => built,
                        None => {
                            let built = custom.build(window, &mut *cx);
                            self.state
                                .borrow_mut()
                                .section_views
                                .insert(id.clone(), built.clone());
                            built
                        }
                    }
                };
                // 自定义正文收起来就是整块裁到 0：高度由内容决定，我们不插值。
                body = body.child(if section_collapsed {
                    div()
                        .overflow_hidden()
                        .h(px(0.))
                        .child(built)
                        .into_any_element()
                } else {
                    built.into_any_element()
                });
                continue;
            }

            let indent = if section.icon.is_some() {
                px(ui::INDENT_STEP)
            } else {
                px(0.)
            };
            // 行先攒成一块，再交给折叠容器包起来：收起时只把容器高度收到 0，
            // 行不卸载——卸载式显隐只能硬切，没有东西可以收放。
            let row_count = section.rows.len();
            let mut rows: Vec<AnyElement> = Vec::with_capacity(row_count);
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
                    .text_color(fg);
                if compact {
                    item = item.justify_center().mx(px(ui::SIDEBAR_PAD_X));
                } else {
                    item = item
                        .mx(px(ui::SIDEBAR_PAD_X))
                        .px(px(ui::ROW_PAD_X))
                        .pl(px(ui::ROW_PAD_X) + indent);
                }
                // 悬停底走 list 系列（DESIGN-UI §8.2）：选中行已有选中底，不再叠加。
                if !is_selected {
                    item = item.hover(|this| this.bg(cx.theme().list_hover));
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
                rows.push(
                    item.on_click(cx.listener(
                        move |_this: &mut SidebarPanel, _, _, cx| {
                            if kind == RowKind::Action {
                                return;
                            }
                            let click_id = click_id.clone();
                            deferred(shell.clone(), cx, move |shell, cx| {
                                shell.on_nav_click(click_id, cx);
                            });
                        },
                    ))
                    .into_any_element(),
                );
            }

            // 折叠容器：高度在 0 与行总高之间插值，行被裁在容器里。
            let height = self.section_height(&section.id, section_collapsed, full, compact, window);
            let clip: AnyElement = div()
                .overflow_hidden()
                .h(px(height))
                .children(rows)
                .into_any_element();
            body = body.child(clip);
        }
        }

        // 侧栏底色半透明：底下是窗口级的背景模糊，于是得到 macOS 的毛玻璃观感。
        // 内容与详情画实色，毛玻璃只出现在侧栏。
        let mut column = v_flex()
            .size_full()
            .bg(bg.opacity(ui::SIDEBAR_GLASS_ALPHA))
            .border_r(px(ui::DIVIDER))
            .border_color(border)
            .child(top)
            .child(title_block)
            .child(body);

        // 底部固定席位：不随滚动，靠上分隔线与滚动的行区分。收起成 rail 时留同侧内边距，
        // 让里面的按钮跟行一样居中收窄。
        let footer: Option<AnyElement> = match (footer_content, footer) {
            (Some(content), _) => {
                let region = crate::surfaces::SidebarRegion {
                    compact,
                    selected: selected.clone(),
                };
                Some(content.build(&region, window, cx).into_any_element())
            }
            (None, Some(view)) => Some(view.build(window, cx).into_any_element()),
            (None, None) => None,
        };
        if let Some(footer) = footer {
            column = column.child(
                div()
                    .flex_shrink_0()
                    .border_t(px(ui::DIVIDER))
                    .border_color(border)
                    .px(px(ui::SIDEBAR_PAD_X))
                    .py(px(ui::SIDEBAR_PAD_BOTTOM))
                    .child(footer),
            );
        }

        column.into_any_element()
    }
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
    /// 整节自定义时的视图工厂；行表优先的契约下它与 `rows` 互斥。
    custom: Option<crate::view::View>,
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
        let muted = cx.theme().muted_foreground;

        // 与右栏同构：Header(标题 + 工具) + Body。没有第二行标签条，
        // 换的是 Body——标题与工具跟着当前条目走。
        let (active, title, tool_views) = {
            let state = self.state.borrow();
            let active = state.core.surfaces.content.active().cloned();
            let title = active
                .as_ref()
                .and_then(|id| state.core.surfaces.content.get(id.as_str()))
                .and_then(|entry| entry.title.clone())
                .unwrap_or_else(|| {
                    let name = state.core.product_name.clone();
                    if name.is_empty() {
                        "还没有打开文件".to_string()
                    } else {
                        name
                    }
                });
            // 头部是全局的：插件只改标题，工具栏上的入口不分归属，注册了就在。
            let tools: Vec<(Id, crate::view::View)> = state
                .core
                .surfaces
                .toolbar
                .on_surface(ToolbarSurface::Content)
                .into_iter()
                .filter(|entry| entry.slot == Slot::Trailing)
                .map(|entry| (entry.id.clone(), entry.view.clone()))
                .collect();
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
        let tools: Vec<AnyElement> = cached_tools(&self.state, tool_views, window, &mut *cx);

        // 关掉的文件标签，其视图实体一并丢掉，免得越开越占地。
        {
            let alive: Vec<Id> = self
                .state
                .borrow()
                .core
                .surfaces
                .content
                .ids()
                .cloned()
                .collect();
            self.state
                .borrow_mut()
                .content_views
                .retain(|id, _| alive.contains(id));
        }

        let head = PanelHeader::new(title).tools(tools).build(cx);

        let body: AnyElement = match built {
            Some(view) => view.into_any_element(),
            None => v_flex()
                .size_full()
                .items_center()
                .justify_center()
                .gap_2()
                .text_sm()
                .text_color(muted)
                .child("还没有打开文件")
                .child(
                    div()
                        .text_xs()
                        .child("在左侧的文件树里点开一个文件，这里就显示它"),
                )
                .into_any_element(),
        };

        // 标签带：Body 里的一层，替掉的是 Body 里的内容，Header 一动不动。
        // 只有一个文件时不出现——一个标签没有「切换」可言，只会白占一行。
        let strip = {
            let (items, current) = {
                let state = self.state.borrow();
                (
                    state.core.surfaces.content.tab_strip_items(),
                    state.core.surfaces.content.active().cloned(),
                )
            };
            if items.len() < 2 {
                None
            } else {
                let panel = cx.entity();
                let state_pick = self.state.clone();
                let pick = std::rc::Rc::new(move |id: Id, cx: &mut gpui_kit::App| {
                    let changed = state_pick
                        .borrow_mut()
                        .core
                        .activate_content(id)
                        .map(|outcome| outcome.changed)
                        .unwrap_or(false);
                    if changed {
                        panel.update(cx, |_, cx| cx.notify());
                    }
                });
                let panel = cx.entity();
                let state_close = self.state.clone();
                let close = std::rc::Rc::new(move |id: Id, cx: &mut gpui_kit::App| {
                    let ok = state_close
                        .borrow_mut()
                        .core
                        .close_file_tab(id.as_str())
                        .is_ok();
                    if ok {
                        panel.update(cx, |_, cx| cx.notify());
                    }
                });
                Some(tab_strip(items, current, pick, close, cx))
            }
        };

        v_flex()
            .size_full()
            .bg(cx.theme().background)
            .child(head)
            .children(strip)
            .child(div().flex_1().min_h_0().child(body))
            .into_any_element()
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

        // 右栏是标签组：开着的详情都挂在标签条上，当前显示其中一个。
        let (tabs, current, tool_views) = {
            let state = self.state.borrow();
            let detail = &state.core.surfaces.detail;
            let tabs: Vec<(Id, String, Option<IconName>)> = detail
                .opened()
                .map(|entry| (entry.id.clone(), entry.title.clone(), entry.icon))
                .collect();
            let current = detail.deck.displayed().cloned();
            let tool_views: Vec<(Id, crate::view::View)> = match current.as_ref() {
                Some(current) => state
                    .core
                    .surfaces
                    .toolbar
                    .visible_in(ToolbarSurface::Detail, Some(current))
                    .into_iter()
                    .filter(|entry| entry.slot == Slot::Trailing)
                    .map(|entry| (entry.id.clone(), entry.view.clone()))
                    .collect(),
                None => Vec::new(),
            };
            (tabs, current, tool_views)
        };

        let Some(current) = current else {
            return div().size_full().bg(bg).into_any_element();
        };

        // 当前这一格的视图：第一次显示时建，之后复用，切标签不重建。
        if !self.state.borrow().detail_views.contains_key(&current) {
            let view = self
                .state
                .borrow()
                .core
                .surfaces
                .detail
                .get(current.as_str())
                .map(|entry| entry.view.clone());
            if let Some(view) = view {
                let built = view.build(window, &mut *cx);
                self.state
                    .borrow_mut()
                    .detail_views
                    .insert(current.clone(), built);
            }
        }

        let built: Option<AnyView> = self
            .state
            .borrow()
            .detail_views
            .get(&current)
            .cloned();
        let tools: Vec<AnyElement> = cached_tools(&self.state, tool_views, window, &mut *cx);

        // 与内容格同构：Header(标题 + 工具) + Body。没有标签条，切换换的是 Body。
        let title = tabs
            .iter()
            .find(|(id, _, _)| *id == current)
            .map(|(_, title, _)| title.clone())
            .unwrap_or_default();
        let expanded = self.state.borrow().core.layout.detail_expanded;

        let mut tools = tools;
        tools.push(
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
                }))
                .into_any_element(),
        );
        tools.push(
            Button::new("hullo-close-detail")
                .ghost()
                .icon(IconName::Close)
                .on_click(cx.listener(|this: &mut DetailPanel, _, _, cx| {
                    deferred(this.shell.clone(), cx, |shell, cx| {
                        if let Err(err) = shell.intent_close_detail(cx) {
                            eprintln!("hullo: 关闭详情失败（{err}）");
                        }
                    });
                }))
                .into_any_element(),
        );

        let head = PanelHeader::new(title).tools(tools).build(cx);

        let body: AnyElement = match built {
            Some(view) => view.into_any_element(),
            None => div().size_full().into_any_element(),
        };

        // 与内容格同一条带：右栏同时开着好几格时，切哪一格有地方点。
        let strip = {
            let items: Vec<(Id, String)> = tabs
                .iter()
                .map(|(id, title, _)| (id.clone(), title.clone()))
                .collect();
            if items.len() < 2 {
                None
            } else {
                let shell = self.shell.clone();
                let pick = std::rc::Rc::new(move |id: Id, cx: &mut gpui_kit::App| {
                    let shell = shell.clone();
                    deferred(shell, cx, move |shell, cx| {
                        let outcome = shell.state.borrow_mut().core.open_detail(id);
                        if let Ok(outcome) = outcome {
                            shell.settle(outcome, cx);
                        }
                    });
                });
                let shell = self.shell.clone();
                let close = std::rc::Rc::new(move |id: Id, cx: &mut gpui_kit::App| {
                    let shell = shell.clone();
                    deferred(shell, cx, move |shell, cx| {
                        let outcome = shell.state.borrow_mut().core.close_detail_of(id);
                        shell.settle(outcome, cx);
                    });
                });
                Some(tab_strip(items, Some(current.clone()), pick, close, cx))
            }
        };

        v_flex()
            .size_full()
            .bg(bg)
            .border_l(px(ui::DIVIDER))
            .border_color(border)
            .child(head)
            .children(strip)
            .child(div().flex_1().min_h_0().child(body))
            .into_any_element()
    }
}

/// Body 顶上的标签带：多个标签时才有，属于 Body，不属于 Header。
///
/// 为什么不放进 Header：Header 的契约是「Title + Toolbar」两段，塞第三段就把所有
/// 面板的头部结构一起改了；而标签换的是 Body 里的内容，本就在 Body 这一层。
fn tab_strip(
    items: Vec<(Id, String)>,
    current: Option<Id>,
    on_pick: std::rc::Rc<dyn Fn(Id, &mut gpui_kit::App)>,
    on_close: std::rc::Rc<dyn Fn(Id, &mut gpui_kit::App)>,
    cx: &gpui_kit::App,
) -> AnyElement {
    let theme = cx.theme();
    let muted = theme.muted_foreground;
    let fg = theme.foreground;
    let border = theme.border;

    let mut row = h_flex()
        .h(px(ui::TAB_STRIP_HEIGHT))
        .flex_shrink_0()
        .px_3()
        .gap(px(ui::TAB_GAP))
        .items_center()
        .border_b(px(ui::DIVIDER))
        .border_color(border)
        .overflow_hidden();

    for (id, title) in items {
        let active = current.as_ref() == Some(&id);
        let pick = on_pick.clone();
        let id_pick = id.clone();
        let close = on_close.clone();
        let id_close = id.clone();
        row = row.child(
            h_flex()
                .id(format!("hullo-tab-{}", id.as_str()))
                .flex_shrink_0()
                .max_w(px(ui::TAB_MAX_WIDTH))
                .h(px(ui::TAB_HEIGHT))
                .px(px(ui::TAB_PAD_X))
                .gap_1()
                .items_center()
                .rounded(px(ui::ROW_RADIUS - 2.))
                .text_xs()
                .cursor_pointer()
                .when(active, |this| {
                    this.bg(fg.opacity(0.08)).text_color(fg)
                })
                .when(!active, |this| {
                    this.text_color(muted).hover(|this| this.bg(fg.opacity(0.04)))
                })
                .on_click(move |_, _, cx| pick(id_pick.clone(), cx))
                .child(div().min_w_0().truncate().child(title))
                .child(
                    Button::new(format!("hullo-tab-close-{}", id.as_str()))
                        .ghost()
                        .xsmall()
                        .icon(IconName::Close)
                        .on_click(move |_, _, cx| {
                            cx.stop_propagation();
                            close(id_close.clone(), cx);
                        }),
                ),
        );
    }

    row.into_any_element()
}

/// 工具栏视图按条目 id 复用实体。
///
/// 头部工具槽每帧都会重新构建元素；如果每帧都 `View::build` 出一个新实体，
/// 鼠标按下命中的是 A 实体、抬起命中的是 B 实体，点击永远不会成立。
fn cached_tools(
    state: &Shared,
    entries: Vec<(Id, crate::view::View)>,
    window: &mut Window,
    cx: &mut gpui_kit::App,
) -> Vec<AnyElement> {
    let mut out = Vec::with_capacity(entries.len());
    for (id, view) in entries {
        let cached = { state.borrow().toolbar_views.get(&id).cloned() };
        let built = match cached {
            Some(built) => built,
            None => {
                let built = view.build(window, cx);
                state.borrow_mut().toolbar_views.insert(id, built.clone());
                built
            }
        };
        out.push(built.into_any_element());
    }
    out
}
