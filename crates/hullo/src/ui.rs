//! 壳私有几何与视觉常量。
//!
//! 这些值只属于壳的母版（侧栏行、轨道头、分隔条、工具轨、设置行）。
//! 控件本身的尺寸档来自组件层（`Sizable`），不在这里重写。

// 宽度三档是唯一的数值来源：`state.rs` 的宽度仲裁直接引用这三个常量，
// `shell/render.rs` 的槽宽也取这里，测试断言同样引用它们。别处不得再写一份 248 / 100 / 320，
// DESIGN-UI.md 的几何表指向这一处，改宽先改这里。

/// 侧栏缺省宽度。
pub const SIDEBAR_WIDTH: f32 = 248.;
/// 侧栏收起为图标轨道时的宽度。
pub const RAIL_WIDTH: f32 = 100.;
/// 详情缺省宽度。
pub const DETAIL_WIDTH: f32 = 520.;
/// 轨道头高度（内容区与详情区顶部）；侧栏顶行同高。
pub const HEADER_HEIGHT: f32 = 48.;
/// 侧栏顶行高度：左侧留给窗口交通灯，右侧放壳自带工具按钮。
pub const TOPBAR_HEIGHT: f32 = 48.;
/// Sheet 的标题条高度。
pub const SHEET_HEADER_HEIGHT: f32 = 52.;
/// Sheet 抽屉动画时长：滑入与滑出同一时长。
pub const SHEET_ANIM: std::time::Duration = std::time::Duration::from_millis(200);
/// 分组的展开/收起动画时长：只动高度，比抽屉短一档，避免侧栏里显得拖沓。
pub const SECTION_ANIM: std::time::Duration = std::time::Duration::from_millis(180);
/// Sheet 背景遮罩的不透明度上限。
pub const SHEET_SCRIM_ALPHA: f32 = 0.25;
/// 折叠态标题交换区的高度：常态露标题，鼠标移上来换成展开按钮。
pub const RAIL_ZONE_HEIGHT: f32 = 44.;
/// 设置面板顶部的让位高度：窗控（交通灯）占掉的那条带子，面板正文从它下面开始，
/// 不与窗控叠在一起（面板是整窗浮层，没有内容栏的横向错位可用）。
pub const SETTINGS_TOP_INSET: f32 = 36.;
/// 侧栏标题块的上内边距。
pub const TITLE_PAD_TOP: f32 = 2.;
/// 侧栏标题块的下内边距。
pub const TITLE_PAD_BOTTOM: f32 = 14.;
/// 侧栏行最小高度。
pub const ROW_HEIGHT: f32 = 36.;
/// 侧栏行圆角。
pub const ROW_RADIUS: f32 = 8.;
/// 侧栏根内边距。
pub const SIDEBAR_PAD_X: f32 = 12.;
/// 行的左右内边距：选中块的底色从根内边距处起，文字再往里一格。
pub const ROW_PAD_X: f32 = 10.;
/// 侧栏内容区的上内边距。
pub const SIDEBAR_PAD_TOP: f32 = 2.;
/// 侧栏底部席位（`SidebarRegistry::footer` / `footer_with`）的上下内边距。
pub const SIDEBAR_PAD_BOTTOM: f32 = 12.;
/// 分组标题上方的留白。
pub const SECTION_TITLE_TOP: f32 = 24.;
/// 收起态分组标题上方的留白：收起后这一节只剩一行标题，
/// 再按展开时的 24 留白会变成两枚标题之间的大空档。
pub const SECTION_TITLE_TOP_COLLAPSED: f32 = 8.;
/// 分组标题下方的留白。
pub const SECTION_TITLE_BOTTOM: f32 = 10.;
/// 小字节头的上下内边距：节头高度靠它撑出可点的目标，而不是靠外留白。
pub const SECTION_LABEL_PAD_Y: f32 = 4.;
/// 图标边长。
pub const ICON_SIZE: f32 = 16.;
/// 行内图标与文字的间距。
pub const ICON_GAP: f32 = 12.;
/// 行相对所在分组的缩进格：分组带图标而未带图标的行，让出一个图标位。
pub const INDENT_STEP: f32 = ICON_SIZE + ICON_GAP;
/// 分隔条视觉宽度。
pub const DIVIDER: f32 = 1.;

// ---- 设置面板（全窗一层，页导航 + 行正文） ----
/// 页导航宽（DESIGN-UI §10 几何表：188）。
pub const SETTINGS_NAV_WIDTH: f32 = 188.;
/// 正文区的内边距。
pub const SETTINGS_PAD: f32 = 16.;
/// 行与行之间的间距。
pub const SETTINGS_ROW_GAP: f32 = 6.;
/// 行最小高度：整行都是点击目标，低于 44 就不好点（设计 §10.4）。
pub const SETTINGS_ROW_HEIGHT: f32 = 44.;
/// 行内的上下内边距。
pub const SETTINGS_ROW_PAD_Y: f32 = 6.;
/// 三段式行里文字与右侧控件的间距。
pub const SETTINGS_COLUMN_GAP: f32 = 24.;
/// 设置面板的开合动画时长（淡入 + 轻微上移）。
pub const SETTINGS_ANIM: std::time::Duration = std::time::Duration::from_millis(160);

// ---- 标签带（Body 里那一层，属于 Body 不属于 Header） ----
pub const TAB_STRIP_HEIGHT: f32 = 36.;
pub const TAB_HEIGHT: f32 = 26.;
pub const TAB_PAD_X: f32 = 10.;
pub const TAB_GAP: f32 = 6.;
/// 一格标签最多这么宽，再长就截断；标签带本身横向滚动，不挤正文。
pub const TAB_MAX_WIDTH: f32 = 180.;
/// 侧栏底色透明度。
///
/// 小于 1 才能透出窗口级的背景模糊；取值过高玻璃感消失，过低文字对比不足。
pub const SIDEBAR_GLASS_ALPHA: f32 = 0.72;

/// 壳的统一缓动：起步快、收尾缓。
///
/// 抽屉滑入滑出与分组收展共用同一条曲线，动效口径只在这里定义一次。
pub fn ease_out_quad(delta: f32) -> f32 {
    1.0 - (1.0 - delta) * (1.0 - delta)
}
