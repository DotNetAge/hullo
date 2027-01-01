use super::{CloseTopSheet, Shell};
use super::panels::{ContentPanel, DetailPanel, SidebarPanel};
use crate::id::Id;
use crate::sheet::{SheetAnim, sheet_layer};
use crate::state::ShellCore;
use crate::surfaces::chrome::SheetEntry;
use crate::surfaces::detail::WidthMode;
use gpui_kit::component::dock::{DockLayout, panel_handle};
use gpui_kit::*;
use std::time::Instant;

impl Shell {
    /// 按当前宽度档重建中心布局：侧栏收窄时它让出的宽度由内容栏接住；
    /// 详情占满主体时它吃掉内容栏那一整片，恢复时交还。
    fn rebuild_center(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (span, content_span, detail_span) = slots(&self.state.borrow().core);
        eprintln!("[hullo] rebuild_center span={span} content={content_span} detail={detail_span}");
        let shown = self.state.borrow().core.displayed_detail().is_some();
        let layout = center_layout(
            &self.sidebar,
            &self.content,
            &self.detail,
            span,
            content_span,
            detail_span,
            shown,
            cx,
        );
        self.applied_sidebar_span = span;
        self.applied_content_span = content_span;
        self.applied_detail_span = detail_span;
        self.dock.update(cx, |area, cx| {
            area.set_center(layout, window, cx);
        });
    }
}

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // 窗口宽是宽度仲裁的输入：占满档按“窗口宽减侧栏”算，不跟踪它就会用旧值算。
        let width = window.bounds().size.width.as_f32();
        let height = window.bounds().size.height.as_f32();
        let (span, content_span, detail_span) = {
            let mut st = self.state.borrow_mut();
            if (st.core.layout.window_width - width).abs() > 0.5 {
                st.core.layout.window_width = width;
            }
            slots(&st.core)
        };
        eprintln!(
            "[hullo] render shown={} spans now=({span},{content_span},{detail_span}) applied=({},{},{})",
            self.state.borrow().core.displayed_detail().is_some(),
            self.applied_sidebar_span,
            self.applied_content_span,
            self.applied_detail_span
        );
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
        let mut root = div()
            .size_full()
            // 基础字重挂在根上，全树继承：gpui 光栅出来的同一字重比网页粗一档，
            // 见 `theme::ui_font_weight` 的说明（可用 HULLO_FONT_WEIGHT 对照）。
            .font_weight(crate::theme::ui_font_weight())
            .child(self.dock.clone())
            .on_action(cx.listener(|this, _: &CloseTopSheet, _, cx| {
                this.intent_close_sheet_top(cx);
            }));

        // Sheet 栈：自底向上铺满整窗，每层各自 occlude（模态）。
        let layers: Vec<SheetEntry> = self
            .state
            .borrow()
            .core
            .surfaces
            .sheet
            .stack()
            .to_vec();
        if std::env::var("HULLO_DEBUG_SHEET").is_ok() && !layers.is_empty() {
            eprintln!("[hullo] sheet layers: {}", layers.len());
        }
        let mut due_closing: Vec<(Id, u64)> = Vec::new();
        for entry in layers.iter() {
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
            let open_epoch = self.sheet_epochs.get(&entry.id).copied().unwrap_or_default();
            let closing = self
                .sheet_closing
                .get(&entry.id)
                .map(|(epoch, deadline)| (*epoch, *deadline));
            root = root.child(sheet_layer(
                entry,
                view,
                trail,
                height,
                SheetAnim {
                    open_epoch,
                    closing: closing.map(|(epoch, _)| epoch),
                },
                cx,
            ));
            // 滑出到点：渲染期只读，出栈推到本轮 effect 末尾（重复渲染重复调度无害，
            // finish_closing_sheets 按代次与栈成员校验，幂等）。
            if let Some((epoch, deadline)) = closing {
                if Instant::now() >= deadline {
                    due_closing.push((entry.id.clone(), epoch));
                }
            }
        }
        if !due_closing.is_empty() {
            cx.defer_in(window, move |this, _window, cx| {
                this.finish_closing_sheets(due_closing, cx)
            });
        }

        root
    }
}

/// 两个固定槽的当前目标宽。详情不显示时它的槽宽无所谓，给缺省档。
pub(super) fn slots(core: &ShellCore) -> (f32, f32, f32) {
    let layout = &core.layout;
    let sidebar = layout.sidebar_span();
    let shown = core.displayed_detail().is_some();
    let detail = if shown {
        // 常规态取当前显示条目自己声明的宽度档（Preferred/OpenMax 由此生效）；
        // 占满态压过一切声明，统一按 MatchContent 算。
        let mode = if layout.detail_expanded {
            WidthMode::MatchContent
        } else {
            core.displayed_detail()
                .and_then(|id| core.surfaces.detail.get(id.as_str()))
                .map(|entry| entry.width_mode)
                .unwrap_or(WidthMode::Default)
        };
        layout.resolve_detail_width(mode)
    } else {
        // 未显示时这一槽不占宽：用 0 参与比较，关闭/打开才能被 render 判到变化。
        0.0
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
///
/// 详情没显示时它整格都不进布局——"关掉详情"是这一格消失，不是把它压成零宽
/// 还留在布局里（留着就永远占着一块，点了关也看不出变化）。
pub(super) fn center_layout(
    sidebar: &Entity<SidebarPanel>,
    content: &Entity<ContentPanel>,
    detail: &Entity<DetailPanel>,
    sidebar_span: f32,
    content_span: f32,
    detail_span: f32,
    shown: bool,
    cx: &App,
) -> DockLayout {
    let layout = DockLayout::h_split()
        .child(
            DockLayout::tabs().panel_view(panel_handle(sidebar.clone()), cx),
            Some(px(sidebar_span)),
        )
        .child(
            DockLayout::tabs().panel_view(panel_handle(content.clone()), cx),
            Some(px(content_span)),
        );
    if shown {
        layout.child(
            DockLayout::tabs().panel_view(panel_handle(detail.clone()), cx),
            Some(px(detail_span)),
        )
    } else {
        layout
    }
}

#[cfg(test)]
mod tests {
    use super::slots;
    use crate::state::ShellCore;
    use crate::surfaces::{ContentEntry, DetailEntry, WidthMode};
    use crate::ui;
    use crate::view::View;

    fn any_view() -> View {
        View::new(|_, _| unreachable!("slots() 只算宽，不建视图"))
    }

    /// 详情常规态的槽宽必须取「当前显示条目自己声明的宽度档」，
    /// 不能让 Preferred/OpenMax 停在枚举里不生效。
    fn core_with_detail(width: WidthMode) -> ShellCore {
        let mut core = ShellCore::new();
        core.surfaces
            .content
            .entry(ContentEntry::new("content-a", any_view()));
        core.surfaces.detail.entry(
            DetailEntry::new("detail-a", "详情", any_view())
                .owner("content-a")
                .width(width),
        );
        core.open_detail("detail-a").expect("条目已注册");
        core
    }

    #[test]
    fn slots_take_the_declared_preferred_width() {
        let core = core_with_detail(WidthMode::Preferred(640));
        let (sidebar, content, detail) = slots(&core);
        assert_eq!(sidebar, ui::SIDEBAR_WIDTH);
        assert_eq!(detail, 640.0, "详情槽宽应是条目声明的 640");
        assert_eq!(sidebar + content + detail, core.layout.window_width);
    }

    #[test]
    fn slots_fall_back_to_shell_default() {
        let core = core_with_detail(WidthMode::Default);
        let (_, _, detail) = slots(&core);
        assert_eq!(detail, ui::DETAIL_WIDTH);
    }

    #[test]
    fn expanded_detail_overrides_declared_width() {
        let mut core = core_with_detail(WidthMode::Preferred(640));
        core.layout.detail_expanded = true;
        let (sidebar, content, detail) = slots(&core);
        assert_eq!(content, 0.0, "占满时内容栏让位");
        assert_eq!(detail, core.layout.window_width - sidebar);
    }
}
