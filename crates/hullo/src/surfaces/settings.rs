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
pub struct PrefRow {
    pub id: Id,
    pub page: Option<Id>,
    pub order: i32,
    pub view: View,
}

impl std::fmt::Debug for PrefRow {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PrefRow").field("id", &self.id).field("page", &self.page).finish()
    }
}

impl PrefRow {
    /// 行即视图：设置行几乎都是“标题 + 控件”的固定排版，所以直接把整行交给插件自绘。
    pub fn new(id: impl Into<Id>, view: impl Into<View>) -> Self {
        PrefRow {
            id: id.into(),
            page: None,
            order: 0,
            view: view.into(),
        }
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
