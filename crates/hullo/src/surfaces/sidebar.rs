use crate::id::Id;
use crate::view::View;
use gpui_kit::assets::IconName;

/// 行尾的小标记。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Badge {
    /// 数字，如未读数。
    Count(u32),
    /// 纯圆点，表示“有更新但不必计数”。
    Dot,
}

/// 行被点击后由谁处理，决定样式与选中语义。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowKind {
    /// 导航行。点中后成为该区的选中项。
    Nav,
    /// 动作行。点中即回调，不改选中项。
    Action,
}

/// 侧栏中的一行。只有数据，没有视图——行由壳渲染，插件不碰几何。
#[derive(Clone)]
pub struct Row {
    pub id: Id,
    pub label: String,
    pub icon: Option<IconName>,
    pub badge: Option<Badge>,
    /// 行尾的次要文字，如时间或状态；与徽标二选一，徽标优先。
    pub trailing: Option<String>,
    pub kind: RowKind,
    /// 动作行的回调；导航行由壳统一切换选中项，不需要回调。
    pub on_click: Option<std::rc::Rc<dyn Fn()>>,
}

impl std::fmt::Debug for Row {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Row")
            .field("id", &self.id)
            .field("label", &self.label)
            .field("kind", &self.kind)
            .field("badge", &self.badge)
            .field("trailing", &self.trailing)
            .field("has_click", &self.on_click.is_some())
            .finish()
    }
}

impl Row {
    pub fn nav(id: impl Into<Id>, label: impl Into<String>) -> Self {        Row {
            id: id.into(),
            label: label.into(),
            icon: None,
            badge: None,
            trailing: None,
            kind: RowKind::Nav,
            on_click: None,
        }
    }

    pub fn action(id: impl Into<Id>, label: impl Into<String>) -> Self {
        Row {
            kind: RowKind::Action,
            ..Row::nav(id, label)
        }
    }

    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn badge(mut self, badge: Badge) -> Self {
        self.badge = Some(badge);
        self
    }

    /// 行尾次要文字。徽标存在时徽标优先。
    pub fn trailing(mut self, trailing: impl Into<String>) -> Self {
        self.trailing = Some(trailing.into());
        self
    }

    pub fn on_click(mut self, f: impl Fn() + 'static) -> Self {
        self.on_click = Some(std::rc::Rc::new(f));
        self
    }
}

/// 一节的内容：要么是壳渲染的行表，要么整节自定义。
pub enum SectionBody {
    Rows(Vec<Row>),
    Custom(View),
}

impl std::fmt::Debug for SectionBody {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SectionBody::Rows(rows) => f.debug_tuple("Rows").field(&rows.len()).finish(),
            SectionBody::Custom(_) => f.write_str("Custom(..)"),
        }
    }
}

/// 侧栏的一节。徽标、分组标题、行与行的间距都由壳决定。
#[derive(Debug)]
pub struct Section {
    pub id: Id,
    pub title: Option<String>,
    pub icon: Option<IconName>,
    pub order: i32,
    pub body: SectionBody,
}

impl Section {
    pub fn new(id: impl Into<Id>) -> Self {
        Section {
            id: id.into(),
            title: None,
            icon: None,
            order: 0,
            body: SectionBody::Rows(Vec::new()),
        }
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn order(mut self, order: i32) -> Self {
        self.order = order;
        self
    }

    /// 追加一行。若本节此前被设为自定义视图，行表会覆盖它（行表优先）。
    pub fn row(&mut self, row: Row) -> &mut Self {
        match &mut self.body {
            SectionBody::Rows(rows) => rows.push(row),
            SectionBody::Custom(_) => self.body = SectionBody::Rows(vec![row]),
        }
        self
    }

    /// 整节自定义。已有行时该调用不生效——行表优先是契约。
    pub fn custom(&mut self, view: impl Into<View>) -> &mut Self {
        if matches!(self.body, SectionBody::Rows(ref rows) if !rows.is_empty()) {
            return self;
        }
        self.body = SectionBody::Custom(view.into());
        self
    }

    pub fn rows(&self) -> &[Row] {
        match &self.body {
            SectionBody::Rows(rows) => rows,
            SectionBody::Custom(_) => &[],
        }
    }
}

/// 交给宿主自定义整栏内容时，能看到的那一点壳态。
///
/// 只给渲染真正需要的东西：收起与否、当前选中项。壳的内部状态不外泄。
#[derive(Clone, Debug, Default)]
pub struct SidebarRegion {
    pub compact: bool,
    pub selected: Option<Id>,
}

/// 宿主自定义的整栏内容。
///
/// 侧栏在装配期拿到的是一份工厂而不是实体：每次都按当前壳态重新构建，
/// 这样 `Sidebar` 一类的组件能拿到最新的 collapsed / selected。
#[derive(Clone)]
pub struct SidebarContent(std::rc::Rc<dyn Fn(&SidebarRegion, &mut gpui_kit::Window, &mut gpui_kit::App) -> gpui_kit::AnyElement + 'static>);

impl std::fmt::Debug for SidebarContent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SidebarContent(..)")
    }
}

impl SidebarContent {
    pub fn new(
        f: impl Fn(&SidebarRegion, &mut gpui_kit::Window, &mut gpui_kit::App) -> gpui_kit::AnyElement
        + 'static,
    ) -> Self {
        SidebarContent(std::rc::Rc::new(f))
    }

    pub(crate) fn build(
        &self,
        region: &SidebarRegion,
        window: &mut gpui_kit::Window,
        cx: &mut gpui_kit::App,
    ) -> gpui_kit::AnyElement {
        (self.0)(region, window, cx)
    }
}

/// 宿主的脚底内容工厂：与 [`SidebarContent`] 同一形状，每帧按当前壳态重建。
///
/// 脚底里的入口（设置、账户这类）展开时带文字，收起成 rail 时只剩图标——
/// 但它得先知道自己在哪一档，所以走工厂而不是固定实体。
#[derive(Clone)]
pub struct SidebarFooterContent(std::rc::Rc<dyn Fn(&SidebarRegion, &mut gpui_kit::Window, &mut gpui_kit::App) -> gpui_kit::AnyView + 'static>);

impl std::fmt::Debug for SidebarFooterContent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SidebarFooterContent(..)")
    }
}

impl SidebarFooterContent {
    pub fn new(
        f: impl Fn(&SidebarRegion, &mut gpui_kit::Window, &mut gpui_kit::App) -> gpui_kit::AnyView
        + 'static,
    ) -> Self {
        SidebarFooterContent(std::rc::Rc::new(f))
    }

    pub(crate) fn build(
        &self,
        region: &SidebarRegion,
        window: &mut gpui_kit::Window,
        cx: &mut gpui_kit::App,
    ) -> gpui_kit::AnyView {
        (self.0)(region, window, cx)
    }
}

/// 侧栏注册表。顶行之下是产品标题块，再往下是若干节，脚底另有一个席位。
#[derive(Default, Debug)]
pub struct SidebarRegistry {
    pub header: Option<View>,
    pub footer: Option<View>,
    /// 收起成 rail 也要变形的脚底内容；设了它，`footer` 让位。
    pub footer_content: Option<SidebarFooterContent>,
    /// 整栏自定义内容。设了它，标题块、节与脚底全部让位——区域归壳，内容归宿主。
    pub content: Option<SidebarContent>,
    /// 侧栏标题块的主标题；留空则整块不渲染。
    pub title: Option<String>,
    /// 标题块的副标题，如版本号或工作区名。
    pub subtitle: Option<String>,
    pub sections: Vec<Section>,
    selected: Option<Id>,
}

impl SidebarRegistry {
    /// 追加一节并返回它，便于直接链式写行。
    pub fn section(&mut self, section: Section) -> &mut Section {
        self.sections.push(section);
        self.sections.last_mut().expect("刚推入的节")
    }

    /// 设置侧栏标题块的主标题。
    pub fn title(&mut self, title: impl Into<String>) -> &mut Self {
        self.title = Some(title.into());
        self
    }

    /// 设置侧栏标题块的副标题。
    pub fn subtitle(&mut self, subtitle: impl Into<String>) -> &mut Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    /// 整栏自定义：宿主自己用组件库的 `Sidebar` 一类搭内容，壳只提供区域。
    ///
    /// 与行表和节级 `custom` 的关系是"整栏优先"：设了整栏内容，其余声明不参与渲染。
    pub fn content(
        &mut self,
        f: impl Fn(&SidebarRegion, &mut gpui_kit::Window, &mut gpui_kit::App) -> gpui_kit::AnyElement
        + 'static,
    ) -> &mut Self {
        self.content = Some(SidebarContent::new(f));
        self
    }

    pub fn header(&mut self, view: impl Into<View>) -> &mut Self {
        self.header = Some(view.into());
        self
    }

    pub fn footer(&mut self, view: impl Into<View>) -> &mut Self {
        self.footer = Some(view.into());
        self
    }

    /// 脚底内容交给工厂：每帧拿当前的 `compact` / `selected` 自己决定形态。
    ///
    /// 与 `footer` 二选一，工厂优先。
    pub fn footer_with(
        &mut self,
        f: impl Fn(&SidebarRegion, &mut gpui_kit::Window, &mut gpui_kit::App) -> gpui_kit::AnyView
        + 'static,
    ) -> &mut Self {
        self.footer_content = Some(SidebarFooterContent::new(f));
        self
    }

    pub fn select(&mut self, id: impl Into<Id>) {
        self.selected = Some(id.into());
    }

    pub fn selected(&self) -> Option<&Id> {
        self.selected.as_ref()
    }

    pub fn row(&self, id: &str) -> Option<(&Section, &Row)> {
        self.sections
            .iter()
            .find_map(|s| s.rows().iter().find(|r| r.id == id).map(|r| (s, r)))
    }

    pub fn remove_row(&mut self, section: &str, row: &str) -> bool {
        let Some(s) = self.sections.iter_mut().find(|s| s.id == section) else {
            return false;
        };
        match &mut s.body {
            SectionBody::Rows(rows) => {
                let before = rows.len();
                rows.retain(|r| r.id != row);
                rows.len() != before
            }
            SectionBody::Custom(_) => false,
        }
    }

    /// 按 order 稳定排序，同 order 保持声明顺序。
    pub(crate) fn sorted(&self) -> Vec<&Section> {
        let mut out: Vec<&Section> = self.sections.iter().collect();
        out.sort_by_key(|s| s.order);
        out
    }
}
