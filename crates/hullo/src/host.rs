use crate::error::ShellError;
use crate::id::Id;
use gpui_kit::App;

/// 壳向外提供的一组意图。
///
/// 这是中介者对外的那一半：插件想知道“能不能打开详情、现在显示的是什么”，
/// 就取这个服务；它不持有壳的实体，也不直接改编排状态。
///
/// 只有详情能开合。侧栏与内容栏是母版的一部分，不存在“关闭”的意图——
/// 侧栏能变的只有宽窄档（`toggle_sidebar_compact`）。
///
/// 每个方法都收 `&mut App`：Rust 里向实体发起变更必须有应用上下文，
/// 这与“由外部决定开合”并不矛盾——决定权仍在调用方。
pub trait ShellHost {
    fn open_detail(&self, id: Id, cx: &mut App) -> Result<(), ShellError>;
    fn close_detail(&self, cx: &mut App) -> Result<(), ShellError>;
    fn collapse_detail(&self, cx: &mut App) -> Result<(), ShellError>;
    fn expand_detail(&self, cx: &mut App) -> Result<(), ShellError>;
    fn activate_content(&self, id: Id, cx: &mut App) -> Result<(), ShellError>;
    fn toggle_sidebar_compact(&self, cx: &mut App) -> Result<(), ShellError>;
    fn displayed_detail(&self, cx: &App) -> Option<Id>;
}
