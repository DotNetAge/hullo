use crate::id::Id;
use crate::view::View;
use gpui_kit::assets::IconName;

/// 设置侧边导航中的一页。
pub struct PrefPage {
    pub id: Id,
    pub title: String,
    pub icon: Option<IconName>,
    pub order: i32,
    pub view: Option<View>,
}

impl std::fmt::Debug for PrefPage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PrefPage")
            .field("id", &self.id)
            .field("title", &self.title)
            .field("order", &self.order)
            .finish()
    }
}

impl PrefPage {
    pub fn new(id: impl Into<Id>, title: impl Into<String>) -> Self {
        PrefPage {
            id: id.into(),
            title: title.into(),
            icon: None,
            order: 0,
            view: None,
        }
    }

    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn order(mut self, order: i32) -> Self {
        self.order = order;
        self
    }

    pub fn view(mut self, view: impl Into<View>) -> Self {
        self.view = Some(view.into());
        self
    }
}

/// 设置中的一行。`page` 为 `None` 时落入内置「通用」页。
///
/// 行有三种形态：
/// - 声明了 `title`：壳按 DESIGN-SURFACES §10.4 排成三段式（标题 / 说明 / 右侧控件），
///   `view` 只画右侧那一段控件；
/// - 声明了 `title` 且 `.body_below()`：壳画标题与说明，`view` 画在**下面一行**、占满整宽
///   （长输入框、清单、错误块这类右侧塞不下的东西用这个）；
/// - 没声明 `title`：`view` 就是整行，插件自己排。
pub struct PrefRow {
    pub id: Id,
    pub page: Option<Id>,
    pub order: i32,
    pub title: Option<String>,
    pub description: Option<String>,
    /// `title` 在场时：正文画在标题下面一行（true）还是右侧一栏（false）。
    pub body_below: bool,
    pub view: View,
}

impl std::fmt::Debug for PrefRow {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PrefRow")
            .field("id", &self.id)
            .field("page", &self.page)
            .field("title", &self.title)
            .field("body_below", &self.body_below)
            .finish()
    }
}

impl PrefRow {
    /// 整行自绘：`view` 即整行。
    pub fn new(id: impl Into<Id>, view: impl Into<View>) -> Self {
        PrefRow {
            id: id.into(),
            page: None,
            order: 0,
            title: None,
            description: None,
            body_below: false,
            view: view.into(),
        }
    }

    /// 三段式行：壳画标题与说明，`view` 只画右侧控件。
    pub fn titled(
        id: impl Into<Id>,
        title: impl Into<String>,
        view: impl Into<View>,
    ) -> Self {
        PrefRow {
            id: id.into(),
            page: None,
            order: 0,
            title: Some(title.into()),
            description: None,
            body_below: false,
            view: view.into(),
        }
    }

    /// 标题在上、正文在下（占满整宽）：右侧塞不下的行用这个。
    pub fn body_below(mut self) -> Self {
        self.body_below = true;
        self
    }

    /// 行说明（可选）：三段式行在标题下那行小字。
    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    pub fn on_page(mut self, page: impl Into<Id>) -> Self {
        self.page = Some(page.into());
        self
    }

    pub fn order(mut self, order: i32) -> Self {
        self.order = order;
        self
    }
}

/// 设置注册表。内置「通用」页恒存在且不可移除。
#[derive(Debug)]
pub struct SettingsRegistry {
    pages: Vec<PrefPage>,
    rows: Vec<PrefRow>,
}

impl Default for SettingsRegistry {
    fn default() -> Self {
        SettingsRegistry {
            pages: vec![PrefPage::new("general", "通用").order(i32::MIN)],
            rows: Vec::new(),
        }
    }
}

impl SettingsRegistry {
    pub const GENERAL: &'static str = "general";

    pub fn page(&mut self, page: PrefPage) -> &mut Self {
        self.pages.push(page);
        self
    }

    pub fn row(&mut self, row: PrefRow) -> &mut Self {
        self.rows.push(row);
        self
    }

    pub fn pages(&self) -> Vec<&PrefPage> {
        let mut out: Vec<&PrefPage> = self.pages.iter().collect();
        out.sort_by_key(|p| p.order);
        out
    }

    pub fn page_of(&self, id: &str) -> Option<&PrefPage> {
        self.pages.iter().find(|p| p.id == id)
    }

    /// 某页下的行。未指定页的行归入「通用」。
    pub fn rows_of(&self, page: &str) -> Vec<&PrefRow> {
        let mut out: Vec<&PrefRow> = self
            .rows
            .iter()
            .filter(|r| r.page.as_ref().map(|p| p.as_str()).unwrap_or(Self::GENERAL) == page)
            .collect();
        out.sort_by_key(|r| r.order);
        out
    }

    /// 全部行，供启动期校验使用。
    pub fn all_rows(&self) -> &[PrefRow] {
        &self.rows
    }

    pub fn remove_page(&mut self, id: &str) -> bool {        if id == Self::GENERAL {
            return false;
        }
        let before = self.pages.len();
        self.pages.retain(|p| p.id != id);
        let removed = self.pages.len() != before;
        if removed {
            self.rows.retain(|r| r.page.as_ref().map(|p| p.as_str()) != Some(id));
        }
        removed
    }
}
