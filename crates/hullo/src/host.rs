use crate::error::ShellError;
use crate::id::Id;
use crate::surfaces::SheetEntry;
use gpui_kit::App;

/// 壳向外提供的一组意图。
///
/// 这是中介者对外的那一半：插件想知道“能不能打开详情、现在显示的是什么”，
/// 就取这个服务；它不持有壳的实体，也不直接改编排状态。
///
/// 详情能开合；Sheet 能压栈与关层（详情是母版的一栏，Sheet 是栈式抽屉——
/// 单据详情、编辑表单这类“盖在当前页上的一层”走 Sheet，跟随侧栏切换的常驻栏走 Detail）。
/// 侧栏与内容栏是母版的一部分，不存在“关闭”的意图——
/// 侧栏能变的只有宽窄档（`toggle_sidebar_compact`）。
///
/// 每个方法都收 `&mut App`：Rust 里向实体发起变更必须有应用上下文，
/// 这与“由外部决定开合”并不矛盾——决定权仍在调用方。
pub trait ShellHost {
    fn open_detail(&self, id: Id, cx: &mut App) -> Result<(), ShellError>;
    /// 关掉当前那一个详情标签。
    fn close_detail(&self, cx: &mut App) -> Result<(), ShellError>;
    /// 关掉指定的那一个详情标签，其他标签不受影响。
    fn close_detail_of(&self, id: Id, cx: &mut App) -> Result<(), ShellError>;
    fn collapse_detail(&self, cx: &mut App) -> Result<(), ShellError>;
    fn expand_detail(&self, cx: &mut App) -> Result<(), ShellError>;
    /// 压入一层 Sheet（fresh 语义）。同 id 已在栈中时旧层出栈、重建新实例——
    /// 每次打开都是全新视图，打开方负责回填真值。
    fn open_sheet(&self, entry: SheetEntry, cx: &mut App) -> Result<(), ShellError>;
    /// 关掉某层 Sheet 及其上面的层。
    fn close_sheet(&self, id: Id, cx: &mut App) -> Result<(), ShellError>;
    fn activate_content(&self, id: Id, cx: &mut App) -> Result<(), ShellError>;
    /// 打开一个文件标签（看或改）。
    ///
    /// 成功返回标签 id。没有人认领这种文件时返回 `Err`——调用方据此发按扩展名的
    /// 通报（`OpenExtension`），而不是让宿主替它兜底。
    fn open_file_tab(
        &self,
        path: std::path::PathBuf,
        intent: crate::surfaces::TabIntent,
        cx: &mut App,
    ) -> Result<Id, ShellError>;
    /// 关掉一个文件标签。
    fn close_file_tab(&self, id: Id, cx: &mut App) -> Result<(), ShellError>;
    /// 文件改名：把开着的标签对上，两端都要。
    fn retitle_file_tab(
        &self,
        from: std::path::PathBuf,
        to: std::path::PathBuf,
        cx: &mut App,
    ) -> Result<(), ShellError>;
    /// 文件不在了：关掉所有指向它的标签。
    fn forget_file_tabs(&self, path: std::path::PathBuf, cx: &mut App) -> Result<(), ShellError>;
    fn toggle_sidebar_compact(&self, cx: &mut App) -> Result<(), ShellError>;
    /// 打开设置面板；`page` 给了就先翻到那一页。
    ///
    /// 设置面板由壳按注册表生成框架（页导航 + 行正文），插件只负责在装配期
    /// 注册页与行、运行期决定「什么时候打开」。开合状态归壳，插件不自己记。
    fn open_settings(&self, page: Option<Id>, cx: &mut App) -> Result<(), ShellError>;
    fn close_settings(&self, cx: &mut App) -> Result<(), ShellError>;
    /// 翻到某一页；面板没开时只记下页，等打开时落在这一页。
    fn select_settings_page(&self, id: Id, cx: &mut App) -> Result<(), ShellError>;
    fn displayed_detail(&self, cx: &App) -> Option<Id>;

    /// 控制面快照：窗口根节点（含各 provider 贡献的节点）。
    ///
    /// 只读，因此只需要 `&App`。壳不支持控制面时返回 `None`。
    #[cfg(feature = "agent")]
    fn agent_snapshot(&self, cx: &App) -> Option<crate::agent::AgentNode> {
        let _ = cx;
        None
    }

    /// 控制面点击：按语义树节点 id 触发对应动作。
    #[cfg(feature = "agent")]
    fn agent_click(&self, target: &str, cx: &mut App) -> Result<(), String> {
        let _ = cx;
        Err(format!("not_found: no clickable node `{target}`"))
    }

    /// 控制面调用：壳级调用由壳处理，其余转给声明了该名字的 provider。
    #[cfg(feature = "agent")]
    fn agent_invoke(
        &self,
        name: &str,
        args: &serde_json::Value,
        cx: &mut App,
    ) -> Result<serde_json::Value, String> {
        let _ = (args, cx);
        Err(format!("not_found: unknown invoke `{name}`"))
    }
}
