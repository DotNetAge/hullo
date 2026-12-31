use crate::ui;
use gpui_kit::component::{ActiveTheme as _, h_flex};
use gpui_kit::*;

/// 内容栏与详情栏共用的头部。
///
/// 几何只在这里定义一次：同一高度、同一左右内边距、同一条下分隔线，
/// 图标与标题同一列，中段先占满，工具槽与动作按钮依次靠右。
/// 零文案壳仍然成立：`title` 由调用方给，没给就是空标题。
pub(super) struct PanelHeader {
    title: String,
    tools: Vec<AnyElement>,
}

impl PanelHeader {
    pub(super) fn new(title: impl Into<String>) -> Self {
        PanelHeader {
            title: title.into(),
            tools: Vec::new(),
        }
    }

    /// 工具槽：来自 `ToolbarSurface` 的 trailing 视图，按注册顺序排在标题右侧。
    pub(super) fn tools(mut self, tools: impl IntoIterator<Item = AnyElement>) -> Self {
        self.tools.extend(tools);
        self
    }

    pub(super) fn build(self, cx: &App) -> AnyElement {
        let mut head = h_flex()
            .h(px(ui::HEADER_HEIGHT))
            .flex_shrink_0()
            .px_3()
            .gap_2()
            .items_center()
            .border_b(px(ui::DIVIDER))
            .border_color(cx.theme().border);
        head = head
            .child(div().text_sm().child(self.title))
            .child(div().flex_1());
        for tool in self.tools {
            head = head.child(tool);
        }
        head.into_any_element()
    }
}
