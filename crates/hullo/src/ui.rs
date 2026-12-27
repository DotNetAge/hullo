//! 壳私有几何与视觉常量。
//!
//! 这些值只属于壳的母版（侧栏行、轨道头、分隔条、工具轨、设置行）。
//! 控件本身的尺寸档来自组件层（`Sizable`），不在这里重写。

/// 侧栏缺省宽度。
pub const SIDEBAR_WIDTH: f32 = 248.;
/// 侧栏收起为图标轨道时的宽度。
pub const RAIL_WIDTH: f32 = 100.;
/// 详情缺省宽度。
pub const DETAIL_WIDTH: f32 = 320.;
/// 轨道头高度（内容区与详情区顶部）；侧栏顶行同高。
pub const HEADER_HEIGHT: f32 = 48.;
/// 侧栏顶行高度：左侧留给窗口交通灯，右侧放壳自带工具按钮。
pub const TOPBAR_HEIGHT: f32 = 48.;
/// Sheet 的标题条高度。
pub const SHEET_HEADER_HEIGHT: f32 = 52.;
/// Sheet 抽屉动画时长：滑入与滑出同一时长。
pub const SHEET_ANIM: std::time::Duration = std::time::Duration::from_millis(200);
/// Sheet 背景遮罩的不透明度上限。
pub const SHEET_SCRIM_ALPHA: f32 = 0.25;
/// 折叠态标题交换区的高度：常态露标题，鼠标移上来换成展开按钮。
pub const RAIL_ZONE_HEIGHT: f32 = 44.;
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
/// 分组标题上方的留白。
pub const SECTION_TITLE_TOP: f32 = 20.;
/// 分组标题下方的留白。
pub const SECTION_TITLE_BOTTOM: f32 = 6.;
/// 图标边长。
pub const ICON_SIZE: f32 = 16.;
/// 行内图标与文字的间距。
pub const ICON_GAP: f32 = 12.;
/// 行相对所在分组的缩进格：分组带图标而未带图标的行，让出一个图标位。
pub const INDENT_STEP: f32 = ICON_SIZE + ICON_GAP;
/// 分隔条视觉宽度。
pub const DIVIDER: f32 = 1.;
/// 侧栏底色透明度。
///
/// 小于 1 才能透出窗口级的背景模糊；取值过高玻璃感消失，过低文字对比不足。
pub const SIDEBAR_GLASS_ALPHA: f32 = 0.72;
