use crate::error::ShellError;
use crate::id::Id;
use crate::surfaces::{Surfaces, TabIntent, WidthMode};
use crate::ui::{DETAIL_WIDTH, RAIL_WIDTH, SIDEBAR_WIDTH};

/// 详情宽度的窗口上限系数：最多占（窗口宽 − 侧栏宽）的 70%。
const DETAIL_MAX_RATIO: f32 = 0.7;

/// 详情宽度的下限。只约束仲裁，不参与绘制，所以留在这一侧。
const DETAIL_MIN: f32 = 240.0;

/// 编排状态。只有壳能写；插件通过 [`crate::ShellHost`] 发意图。
///
/// 侧栏与内容栏是母版的一部分，没有“关闭”这个状态——只有详情可关。
/// 所以这里不存在 `sidebar_visible` / `content_visible`：能变的只有侧栏的宽窄档、
/// 详情在不在、以及条带的显隐。
#[derive(Debug, Clone)]
pub struct Layout {
    /// 侧栏收成图标轨道（RAIL_WIDTH 宽），文字隐去、只剩图标。
    pub sidebar_compact: bool,
    /// 内容栏自身的头部条带。
    pub header_visible: bool,
    /// 内容栏自身的底部条带。
    pub footer_visible: bool,
    /// 详情是否横向撑开（收起时整条详情不占宽）。
    pub detail_expanded: bool,
    pub sidebar_width: f32,
    pub detail_width: f32,
    pub window_width: f32,
}

impl Default for Layout {
    fn default() -> Self {
        Layout {
            sidebar_compact: false,
            header_visible: true,
            footer_visible: true,
            detail_expanded: false,
            sidebar_width: SIDEBAR_WIDTH,
            detail_width: DETAIL_WIDTH,
            window_width: 1280.0,
        }
    }
}

impl Layout {
    /// 详情可用的最大宽度：主体的 70%。
    ///
    /// 主体 = 窗口宽 − 侧栏占宽。内容栏永远在场，所以不需要“内容收起就解限”的分支。
    pub fn detail_max(&self) -> f32 {
        ((self.window_width - self.sidebar_span()).max(0.0) * DETAIL_MAX_RATIO).max(DETAIL_MIN)
    }

    pub fn sidebar_span(&self) -> f32 {
        if self.sidebar_compact {
            RAIL_WIDTH
        } else {
            self.sidebar_width
        }
    }

    /// 仲裁详情宽度：OpenMax > MatchContent > Preferred > 壳缺省，再统一夹到 [MIN, max]。
    pub fn resolve_detail_width(&self, mode: WidthMode) -> f32 {
        let max = self.detail_max();
        // 占满档不受 70% 上限约束：它要的正是内容区那一片，也就是侧栏以外的全部。
        // 内容栏这一轮不参与布局（见 ContentPanel::visible），它那一格整个归详情。
        if mode == WidthMode::MatchContent {
            return (self.window_width - self.sidebar_span()).max(DETAIL_MIN);
        }
        let raw = match mode {
            WidthMode::Default => DETAIL_WIDTH,
            WidthMode::Preferred(px) => px as f32,
            WidthMode::MatchContent => unreachable!("占满档在上面单独处理"),
            WidthMode::OpenMax => max,
        };
        raw.clamp(DETAIL_MIN, max)
    }

    pub fn open_detail(&mut self) {
        self.detail_expanded = true;
    }

    pub fn collapse_detail(&mut self) {
        self.detail_expanded = false;
    }

    pub fn toggle_sidebar_compact(&mut self) {
        self.sidebar_compact = !self.sidebar_compact;
    }
}

/// 设置面板的开合与当前页。
///
/// 两件事都归壳（DESIGN-SURFACES §10.3）：插件只注册页与行，开合与翻页由壳持有，
/// 外部经 [`crate::ShellHost`] 触发。`open` 是唯一真值——面板在不在，不看谁点了什么。
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct SettingsState {
    pub open: bool,
    /// 当前页；`None` 表示还没挑，按注册表顺序取第一页。
    pub page: Option<Id>,
}

impl SettingsState {
    pub fn is_open(&self) -> bool {
        self.open
    }
}

/// 一次意图被接受后的结果：壳据此重绘，必要时真正卸载被淘汰的条目。
#[derive(Debug, Default, PartialEq, Eq)]
pub struct IntentOutcome {
    pub changed: bool,
    /// 需要从视图缓存中清除的详情条目（已被池淘汰）。
    pub evicted: Vec<Id>,
}

impl IntentOutcome {
    fn unchanged() -> Self {
        IntentOutcome::default()
    }

    fn changed() -> Self {
        IntentOutcome {
            changed: true,
            evicted: Vec::new(),
        }
    }
}

/// 意图层：把“外部想做的事”翻译成对编排状态与显示位的操作。
///
/// 与 `ShellHost` 分开是为了让这一层完全可测——不碰窗口、不碰实体。
pub struct ShellCore {
    pub layout: Layout,
    pub surfaces: Surfaces,
    /// 设置面板的开合与当前页。
    pub settings: SettingsState,
    /// 产品名：窗口标题与内容格空态标题都用它。
    pub product_name: String,
}

impl ShellCore {
    pub fn new() -> Self {
        ShellCore {
            layout: Layout::default(),
            surfaces: Surfaces::default(),
            settings: SettingsState::default(),
            product_name: String::new(),
        }
    }

    /// 打开设置面板；给了页就先翻到那一页，没给则保持当前页（首开取第一页）。
    pub fn open_settings(&mut self, page: Option<Id>) -> Result<IntentOutcome, ShellError> {
        let mut changed = false;
        if let Some(page) = page {
            if self.surfaces.settings.page_of(page.as_str()).is_none() {
                return Err(ShellError::NotFound(page));
            }
            if self.settings.page.as_ref() != Some(&page) {
                self.settings.page = Some(page);
                changed = true;
            }
        }
        if !self.settings.open {
            self.settings.open = true;
            changed = true;
        }
        Ok(if changed {
            IntentOutcome::changed()
        } else {
            IntentOutcome::unchanged()
        })
    }

    pub fn close_settings(&mut self) -> IntentOutcome {
        if !self.settings.open {
            return IntentOutcome::unchanged();
        }
        self.settings.open = false;
        IntentOutcome::changed()
    }

    /// 翻到某一页（面板没开时只记下页，等开的时候落在这一页）。
    pub fn select_settings_page(&mut self, id: impl Into<Id>) -> Result<IntentOutcome, ShellError> {
        let id = id.into();
        if self.surfaces.settings.page_of(id.as_str()).is_none() {
            return Err(ShellError::NotFound(id));
        }
        if self.settings.page.as_ref() == Some(&id) {
            return Ok(IntentOutcome::unchanged());
        }
        self.settings.page = Some(id);
        Ok(IntentOutcome::changed())
    }

    /// 当前该画哪一页：声明过的当前页，否则注册表里的第一页。
    pub fn settings_page(&self) -> Option<Id> {
        if let Some(page) = self.settings.page.clone() {
            if self.surfaces.settings.page_of(page.as_str()).is_some() {
                return Some(page);
            }
        }
        self.surfaces
            .settings
            .pages()
            .first()
            .map(|page| page.id.clone())
    }

    pub fn open_detail(&mut self, id: impl Into<Id>) -> Result<IntentOutcome, ShellError> {
        let id = id.into();
        if self.surfaces.detail.get(id.as_str()).is_none() {
            return Err(ShellError::NotFound(id));
        }
        let evicted = self.surfaces.detail.deck.open(id);
        Ok(IntentOutcome {
            changed: true,
            evicted,
        })
    }

    /// 关掉当前那一个标签。右栏是标签组，关掉一个不等于整栏收起。
    pub fn close_detail(&mut self) -> IntentOutcome {
        if self.surfaces.detail.deck.displayed().is_none() {
            return IntentOutcome::unchanged();
        }
        let evicted = self.surfaces.detail.deck.close_current();
        IntentOutcome {
            changed: true,
            evicted,
        }
    }

    /// 关掉指定的那一个标签（本来没开则什么都不变）。
    pub fn close_detail_of(&mut self, id: impl Into<Id>) -> IntentOutcome {
        let id = id.into();
        let evicted = self.surfaces.detail.deck.close(id.as_str());
        if evicted.is_empty() {
            return IntentOutcome::unchanged();
        }
        IntentOutcome {
            changed: true,
            evicted,
        }
    }

    pub fn collapse_detail(&mut self) -> IntentOutcome {
        if !self.layout.detail_expanded {
            return IntentOutcome::unchanged();
        }
        self.layout.collapse_detail();
        IntentOutcome::changed()
    }

    pub fn expand_detail(&mut self) -> IntentOutcome {
        if self.layout.detail_expanded {
            return IntentOutcome::unchanged();
        }
        self.layout.open_detail();
        IntentOutcome::changed()
    }

    pub fn activate_content(&mut self, id: impl Into<Id>) -> Result<IntentOutcome, ShellError> {
        let id = id.into();
        if !self.surfaces.content.activate(id.clone()) {
            return Err(ShellError::NotFound(id));
        }
        Ok(IntentOutcome::changed())
    }

    /// 打开一个文件标签。没人认领时返回 `None`，由调用方决定怎么通报。
    pub fn open_file_tab(&mut self, path: &std::path::Path, intent: TabIntent) -> Option<Id> {
        self.surfaces.content.open_tab(path, intent)
    }

    pub fn close_file_tab(&mut self, id: &str) -> Result<IntentOutcome, ShellError> {
        if !self.surfaces.content.close_file(id) {
            return Err(ShellError::NotFound(Id::from(id.to_string())));
        }
        Ok(IntentOutcome::changed())
    }

    pub fn retitle_file_tab(&mut self, from: &std::path::Path, to: &std::path::Path) -> bool {
        self.surfaces.content.retitle_file(from, to)
    }

    pub fn forget_file_tabs(&mut self, path: &std::path::Path) -> usize {
        self.surfaces.content.forget_file(path)
    }

    pub fn displayed_detail(&self) -> Option<&Id> {
        self.surfaces.detail.deck.displayed()
    }
}

impl Default for ShellCore {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::surfaces::PrefPage;
    use crate::view::View;
    use gpui_kit::AnyView;

    fn approx(a: f32, b: f32) -> bool {
        (a - b).abs() < 0.01
    }

    /// 设置面板：开合与当前页都是壳的真值，插件的页必须存在才能翻过去。
    #[test]
    fn settings_open_close_and_pages() {
        let mut core = ShellCore::new();
        core.surfaces
            .settings
            .page(PrefPage::new("bega", "壁格").order(0));
        // 内置「通用」页恒在第一（order = i32::MIN）。
        assert_eq!(core.settings_page().unwrap().as_str(), "general");
        assert!(!core.settings.is_open());

        let outcome = core.open_settings(None).expect("通用页存在");
        assert!(outcome.changed);
        assert!(core.settings.is_open());
        assert_eq!(core.settings_page().unwrap().as_str(), "general");

        // 翻页：页存在才受理，重复翻同一页不产生变化。
        assert!(core.select_settings_page("bega").unwrap().changed);
        assert_eq!(core.settings_page().unwrap().as_str(), "bega");
        assert!(!core.select_settings_page("bega").unwrap().changed);
        assert!(core.select_settings_page("nope").is_err());

        // 关掉：再关一次不再产生变化。
        assert!(core.close_settings().changed);
        assert!(!core.settings.is_open());
        assert!(!core.close_settings().changed);
        // 面板关着时记下的页，下次打开仍落在这一页。
        assert!(core.open_settings(Some("bega".into())).unwrap().changed);
        assert_eq!(core.settings_page().unwrap().as_str(), "bega");
        assert!(core.open_settings(Some("missing".into())).is_err());
    }

    /// 行的两种形态：带标题的交壳排三段式，不带标题的是整行自绘。
    #[test]
    fn pref_row_shapes() {
        let any = || View::new(|_, _| -> AnyView { unreachable!("只验证结构，不建视图") });
        let titled = crate::surfaces::PrefRow::titled("row-a", "后端地址", any())
            .description("bega REST 基址")
            .on_page("bega")
            .order(1);
        assert_eq!(titled.title.as_deref(), Some("后端地址"));
        assert_eq!(titled.description.as_deref(), Some("bega REST 基址"));
        let block = crate::surfaces::PrefRow::new("row-b", any());
        assert!(block.title.is_none(), "没标题的行由插件整行自绘");
    }

    #[test]
    fn detail_width_arbitration_priority() {
        let mut layout = Layout::default();
        layout.window_width = 1200.0;
        layout.sidebar_width = SIDEBAR_WIDTH;
        // 上限 = (1200-248)*0.7 = 666.4
        assert_eq!(layout.resolve_detail_width(WidthMode::Default), DETAIL_WIDTH);
        assert_eq!(layout.resolve_detail_width(WidthMode::Preferred(500)), 500.0);
        assert!(approx(layout.resolve_detail_width(WidthMode::Preferred(900)), 666.4));
        assert!(approx(layout.resolve_detail_width(WidthMode::OpenMax), 666.4));
        // 占满档不吃 70% 上限：1200-248-100 = 852
        // 占满档不吃 70% 上限：侧栏以外的全部 = 1200-248 = 952
        assert!(approx(layout.resolve_detail_width(WidthMode::MatchContent), 952.0));
    }

    #[test]
    fn compact_sidebar_widens_the_body_but_keeps_the_cap() {
        let mut layout = Layout::default();
        layout.window_width = 1200.0;
        assert!(approx(layout.sidebar_span(), SIDEBAR_WIDTH));
        layout.toggle_sidebar_compact();
        assert!(approx(layout.sidebar_span(), RAIL_WIDTH));
        // 上限 = (1200-100)*0.7 = 770
        assert!(approx(
            layout.resolve_detail_width(WidthMode::OpenMax),
            (1200.0 - RAIL_WIDTH) * 0.7
        ));
    }

    #[test]
    fn detail_never_exceeds_min_even_in_a_narrow_window() {
        let mut layout = Layout::default();
        layout.window_width = 300.0;
        assert!(approx(layout.resolve_detail_width(WidthMode::Default), DETAIL_MIN));
    }
}
