//! 设置面板：壳按注册表自动生成的整窗面板（DESIGN-SURFACES §10.4）。
//!
//! 插件只注册页与行；导航、三段式排版、开合与翻页全在这里，插件不碰框架。
//! 面板是「浮层带里的一层」：铺满窗口、不透明、挡住下层点击（`occlude`），
//! 但层级低于 Sheet——设置打开时仍能被单据抽屉压住，与设计的分层顺序一致。

use super::Shell;
use crate::id::Id;
use crate::ui;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, h_flex, v_flex};
use gpui_kit::*;
use std::collections::HashSet;

/// 一页里待画的一行：视图先攒下来，等放下 `state` 的借用再建实体。
struct RowPlan {
    id: Id,
    title: Option<String>,
    description: Option<String>,
    body_below: bool,
    view: crate::view::View,
}

impl Shell {
    /// 当前该画的一批行（已排序），以及当前页的标题。
    fn settings_plan(&self) -> (String, Vec<RowPlan>) {
        let state = self.state.borrow();
        let core = &state.core;
        let Some(page_id) = core.settings_page() else {
            return (String::new(), Vec::new());
        };
        let title = core
            .surfaces
            .settings
            .page_of(page_id.as_str())
            .map(|page| page.title.clone())
            .unwrap_or_default();
        let rows = core
            .surfaces
            .settings
            .rows_of(page_id.as_str())
            .into_iter()
            .map(|row| RowPlan {
                id: row.id.clone(),
                title: row.title.clone(),
                description: row.description.clone(),
                body_below: row.body_below,
                view: row.view.clone(),
            })
            .collect();
        (title, rows)
    }

    /// 行视图按 id 复用：设置行里有输入框、下拉、探活结果，每帧重建新实体
    /// 会把这些状态一起丢掉（输一个字就跳回初值）。
    fn settings_row_view(
        &mut self,
        row: &RowPlan,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyView {
        let cached = self.state.borrow().settings_views.get(&row.id).cloned();
        if let Some(cached) = cached {
            return cached;
        }
        let built = row.view.build(window, &mut *cx);
        self.state
            .borrow_mut()
            .settings_views
            .insert(row.id.clone(), built.clone());
        built
    }

    /// 页面快照：页 id / 标题 / 图标，供导航列表使用。
    fn settings_pages(&self) -> (Vec<(Id, String)>, Option<Id>) {
        let state = self.state.borrow();
        let pages = state
            .core
            .surfaces
            .settings
            .pages()
            .into_iter()
            .map(|page| (page.id.clone(), page.title.clone()))
            .collect();
        (pages, state.core.settings_page())
    }

    /// 渲染整窗设置面板。没开就返回 `None`，壳不出这一层。
    pub(super) fn settings_panel(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !self.state.borrow().core.settings.is_open() {
            return None;
        }
        // 打开即把焦点交给面板：Esc 才能就近生效，输入框也不必先点一下。
        if !self.settings_focus.is_focused(window) {
            window.focus(&self.settings_focus, &mut *cx);
        }

        let muted = cx.theme().muted_foreground;
        let border = cx.theme().border;
        let fg = cx.theme().foreground;
        let accent = cx.theme().list_active;
        let bg = cx.theme().background;

        let (pages, current) = self.settings_pages();
        let (page_title, rows) = self.settings_plan();
        // 已消失的页/行：缓存按当前注册表剪一次，不留在内存里攒着。
        {
            let alive: HashSet<Id> = rows.iter().map(|row| row.id.clone()).collect();
            self.state
                .borrow_mut()
                .settings_views
                .retain(|key, _| alive.contains(key));
        }

        // 左导航：宽 188（DESIGN-UI 几何表），整列只在页多到装不下时滚动。
        let mut nav = v_flex()
            .id("hullo-settings-nav")
            .w(px(ui::SETTINGS_NAV_WIDTH))
            .h_full()
            .flex_shrink_0()
            .p(px(ui::SIDEBAR_PAD_X))
            .gap(px(2.))
            .border_r(px(ui::DIVIDER))
            .border_color(border)
            .overflow_y_scroll();
        for (id, title) in pages {
            let is_current = current.as_ref() == Some(&id);
            let mut item = h_flex()
                .id(format!("hullo-settings-page-{}", id.as_str()))
                .h(px(ui::ROW_HEIGHT))
                .px(px(ui::ROW_PAD_X))
                .gap(px(ui::ICON_GAP))
                .items_center()
                .rounded(px(ui::ROW_RADIUS))
                .text_sm()
                .text_color(fg)
                .cursor_pointer()
                .child(div().flex_1().min_w_0().child(title.clone()));
            if is_current {
                item = item.bg(accent);
            } else {
                item = item.hover(|this| this.bg(cx.theme().list_hover));
            }
            let click_id = id.clone();
            nav = nav.child(item.on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                let outcome = this.state.borrow_mut().core.select_settings_page(click_id.clone());
                if let Ok(outcome) = outcome {
                    this.settle(outcome, cx);
                }
            })));
        }

        // 右正文：每行两段或整块，行之间弱分隔线（设计 §10.4）。
        let mut body = v_flex()
            .id("hullo-settings-body")
            .flex_1()
            .min_w_0()
            .h_full()
            .p(px(ui::SETTINGS_PAD))
            .gap(px(ui::SETTINGS_ROW_GAP))
            .overflow_y_scroll();
        let last = rows.len().saturating_sub(1);
        for (index, row) in rows.iter().enumerate() {
            let view = self.settings_row_view(row, window, cx);
            match (&row.title, &row.description) {
                // 标题在上、正文在下：右侧塞不下的行（长输入、清单、错误块）。
                (Some(title), description) if row.body_below => {
                    let mut text = v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap(px(2.))
                        .child(div().text_sm().text_color(fg).child(title.clone()));
                    if let Some(description) = description {
                        text = text.child(
                            div()
                                .text_xs()
                                .text_color(muted)
                                .child(description.clone()),
                        );
                    }
                    text = text.child(div().pt(px(ui::SETTINGS_ROW_GAP)).child(view));
                    body = body.child(
                        v_flex()
                            .id(format!("hullo-settings-row-{}", row.id.as_str()))
                            .w_full()
                            .py(px(ui::SETTINGS_ROW_PAD_Y))
                            .px(px(ui::SIDEBAR_PAD_X))
                            .gap(px(2.))
                            .child(text),
                    );
                }
                (Some(title), description) => {
                    let mut text = v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap(px(2.))
                        .child(div().text_sm().text_color(fg).child(title.clone()));
                    if let Some(description) = description {
                        text = text.child(
                            div()
                                .text_xs()
                                .text_color(muted)
                                .child(description.clone()),
                        );
                    }
                    body = body.child(
                        h_flex()
                            .id(format!("hullo-settings-row-{}", row.id.as_str()))
                            .w_full()
                            .min_h(px(ui::SETTINGS_ROW_HEIGHT))
                            .items_center()
                            .gap(px(ui::SETTINGS_COLUMN_GAP))
                            .px(px(ui::SIDEBAR_PAD_X))
                            .py(px(ui::SETTINGS_ROW_PAD_Y))
                            .rounded(px(ui::ROW_RADIUS))
                            .child(text)
                            .child(div().flex_shrink_0().child(view)),
                    );
                }
                // 没给标题：插件自己就是整行（多控件横排、整块清单这类）。
                (None, _) => {
                    body = body.child(
                        v_flex()
                            .id(format!("hullo-settings-block-{}", row.id.as_str()))
                            .w_full()
                            .py(px(ui::SETTINGS_ROW_PAD_Y))
                            .child(view),
                    );
                }
            }
            // 行与行之间一条弱分隔线（不画最后一行下面那条，尾巴不吊着）。
            if index != last {
                body = body.child(
                    div()
                        .w_full()
                        .h(px(ui::DIVIDER))
                        .bg(border)
                        .my(px(ui::SETTINGS_ROW_GAP)),
                );
            }
        }

        // 一页没有任何行：给一句说明，不留白（否则用户以为面板坏了）。
        if rows.is_empty() {
            body = body.child(
                div()
                    .px(px(ui::SIDEBAR_PAD_X))
                    .py(px(ui::SETTINGS_ROW_PAD_Y))
                    .text_sm()
                    .text_color(muted)
                    .child("这一页暂时没有可调项"),
            );
        }

        let head = h_flex()
            .h(px(ui::HEADER_HEIGHT))
            .flex_shrink_0()
            .px(px(ui::SIDEBAR_PAD_X))
            .items_center()
            .gap(px(ui::ICON_GAP))
            .border_b(px(ui::DIVIDER))
            .border_color(border)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_sm()
                    .font_weight(gpui_kit::FontWeight::MEDIUM)
                    .child(if page_title.is_empty() {
                        "设置".to_string()
                    } else {
                        page_title
                    }),
            )
            .child(
                Button::new("hullo-settings-close")
                    .ghost()
                    .label("完成")
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.intent_close_settings(cx);
                    })),
            );

        let panel = v_flex()
            .id("hullo-settings")
            .absolute()
            .top(px(0.))
            .left(px(0.))
            .size_full()
            .bg(bg)
            .track_focus(&self.settings_focus)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                // 面板在场时 Esc 先退面板（焦点在面板上，就近生效）。
                if event.keystroke.key == "escape" {
                    this.intent_close_settings(cx);
                }
            }))
            .child(head)
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .items_start()
                    .overflow_hidden()
                    .child(nav)
                    .child(body),
            );

        // 淡入 + 轻微上移（设计 §10.4「开合：淡入 + 轻微上移」）。缓动与抽屉同一曲线。
        let epoch = self.anim_epoch;
        Some(
            panel
                .occlude()
                .with_animation(
                    format!("hullo-settings-in-{epoch}"),
                    Animation::new(ui::SETTINGS_ANIM).with_easing(ui::ease_out_quad),
                    // 顶部让位与入场位移合成一个 padding：动画每帧都会重写 pt，
                    // 单写一次静态 pt 会被它冲成 0（面板钻到窗控底下）。
                    |el, delta| {
                        el.opacity(delta)
                            .pt(px(ui::SETTINGS_TOP_INSET + (1.0 - delta) * 8.0))
                    },
                )
                .into_any_element(),
        )
    }
}
