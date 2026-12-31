use crate::id::Id;
use crate::view::View;
use gpui_kit::assets::IconName;

/// 详情宽度声明。四条声明有固定优先级，仲裁在壳内完成。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WidthMode {
    /// 交给壳的缺省宽度。
    Default,
    /// 期望宽度（逻辑像素），仍受窗口上限约束。
    Preferred(u32),
    /// 与内容区等宽。
    MatchContent,
    /// 尽量撑开，只受窗口上限约束。
    OpenMax,
}

/// 详情区的一个条目。标题必填——详情是“某个东西的细节”，没有无名详情。
pub struct DetailEntry {
    pub id: Id,
    pub title: String,
    pub icon: Option<IconName>,
    /// 归属内容条目。是该详情“附着在哪个内容上”的唯一线索，也是跟随切换的依据。
    pub owner: Option<Id>,
    /// 默认工具（出现在详情右上角工具轨的前段）。
    pub default_tools: Vec<View>,
    pub width_mode: WidthMode,
    /// 内容自绘外框（用于视频、画布这类需要贴边的视图）。
    pub flush: bool,
    pub view: View,
}

impl std::fmt::Debug for DetailEntry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DetailEntry")
            .field("id", &self.id)
            .field("title", &self.title)
            .field("owner", &self.owner)
            .field("width_mode", &self.width_mode)
            .field("flush", &self.flush)
            .finish()
    }
}

impl DetailEntry {
    pub fn new(id: impl Into<Id>, title: impl Into<String>, view: impl Into<View>) -> Self {
        DetailEntry {
            id: id.into(),
            title: title.into(),
            icon: None,
            owner: None,
            default_tools: Vec::new(),
            width_mode: WidthMode::Default,
            flush: false,
            view: view.into(),
        }
    }

    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn owner(mut self, owner: impl Into<Id>) -> Self {
        self.owner = Some(owner.into());
        self
    }

    pub fn width(mut self, mode: WidthMode) -> Self {
        self.width_mode = mode;
        self
    }

    pub fn flush(mut self, flush: bool) -> Self {
        self.flush = flush;
        self
    }

    pub fn tool(mut self, tool: impl Into<View>) -> Self {
        self.default_tools.push(tool.into());
        self
    }
}

/// 右栏挂着的详情标签：开着哪些、当前看哪一个。
///
/// 与内容区那“一格”不同，这里不按顶替工作：`open` 只让某个条目成为当前，
/// 已经在标签里的条目一个都不退出。右栏因此能同时挂着助手、文件树、数据库
/// 这类各自独立的条目，靠标签切换，互不占位。
/// 上限按标签数算，超出后从最久没看的那个开始关，被关掉的由壳负责卸载。
#[derive(Debug)]
pub struct DetailDeck {
    /// 开着的标签，顺序即显示顺序。
    tabs: Vec<Id>,
    /// 当前显示的那个。
    current: Option<Id>,
    /// 最近使用在前，超出上限时从这里挑最久没看的关掉。
    used: Vec<Id>,
    capacity: usize,
}

impl Default for DetailDeck {
    fn default() -> Self {
        DetailDeck {
            tabs: Vec::new(),
            current: None,
            used: Vec::new(),
            capacity: 8,
        }
    }
}

impl DetailDeck {
    pub fn with_capacity(capacity: usize) -> Self {
        DetailDeck {
            capacity: capacity.max(1),
            ..Default::default()
        }
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    pub fn set_capacity(&mut self, capacity: usize) -> Vec<Id> {
        self.capacity = capacity.max(1);
        self.trim()
    }

    pub fn displayed(&self) -> Option<&Id> {
        self.current.as_ref()
    }

    /// 开着的标签，按打开顺序。
    pub fn tabs(&self) -> &[Id] {
        &self.tabs
    }

    pub fn is_open(&self, id: &str) -> bool {
        self.tabs.iter().any(|t| t == id)
    }

    /// 打开一个详情：不在标签里就加一个标签，已在就只切过去。
    /// 唯一的例外是超出上限——最久没看的那个被关掉，返回给壳卸载。
    pub fn open(&mut self, id: Id) -> Vec<Id> {
        if !self.tabs.contains(&id) {
            self.tabs.push(id.clone());
        }
        self.current = Some(id.clone());
        self.touch(&id);
        self.trim()
    }

    /// 关掉一个标签，返回需要卸载的条目（本来就没开则空）。
    /// 关的是当前那个时，当前让给右邻，没有右邻则让给最后一个。
    pub fn close(&mut self, id: &str) -> Vec<Id> {
        let Some(pos) = self.tabs.iter().position(|t| t == id) else {
            return Vec::new();
        };
        self.tabs.remove(pos);
        self.used.retain(|u| u != id);
        if self.current.as_ref().is_some_and(|c| c.as_str() == id) {
            self.current = self.tabs.get(pos).or_else(|| self.tabs.last()).cloned();
        }
        vec![Id::from(id.to_string())]
    }

    /// 关掉当前显示的那个。
    pub fn close_current(&mut self) -> Vec<Id> {
        match self.current.clone() {
            Some(id) => self.close(id.as_str()),
            None => Vec::new(),
        }
    }

    /// 条目被移除时从标签里彻底摘掉（卸载由条目移除那一侧负责）。
    pub fn forget(&mut self, id: &str) {
        let Some(pos) = self.tabs.iter().position(|t| t == id) else {
            return;
        };
        self.tabs.remove(pos);
        self.used.retain(|u| u != id);
        if self.current.as_ref().is_some_and(|c| c.as_str() == id) {
            self.current = self.tabs.get(pos).or_else(|| self.tabs.last()).cloned();
        }
    }

    fn touch(&mut self, id: &Id) {
        self.used.retain(|u| u != id);
        self.used.insert(0, id.clone());
    }

    /// 超出上限后从最久没看的开始关，当前那个不关。
    fn trim(&mut self) -> Vec<Id> {
        let mut evicted = Vec::new();
        while self.tabs.len() > self.capacity {
            let victim = self
                .used
                .iter()
                .rev()
                .find(|id| self.tabs.contains(*id) && self.current.as_ref() != Some(*id))
                .cloned();
            let Some(id) = victim else {
                // 只剩当前这一个，不能再关。
                break;
            };
            self.tabs.retain(|t| t != &id);
            self.used.retain(|u| u != &id);
            evicted.push(id);
        }
        evicted
    }
}

/// 详情注册表：条目表 + 标签组。
#[derive(Default, Debug)]
pub struct DetailRegistry {
    entries: Vec<DetailEntry>,
    pub deck: DetailDeck,
}

impl DetailRegistry {
    pub fn entry(&mut self, entry: DetailEntry) -> &mut Self {
        self.entries.push(entry);
        self
    }

    pub fn get(&self, id: &str) -> Option<&DetailEntry> {
        self.entries.iter().find(|e| e.id == id)
    }

    pub fn displayed_entry(&self) -> Option<&DetailEntry> {
        let id = self.deck.displayed()?;
        self.get(id.as_str())
    }

    /// 用声明的最新数据覆盖同 id 条目（标题、宽度、工具都可能变）。
    pub fn update(&mut self, entry: DetailEntry) -> bool {
        match self.entries.iter_mut().find(|e| e.id == entry.id) {
            Some(slot) => {
                *slot = entry;
                true
            }
            None => false,
        }
    }

    pub fn remove(&mut self, id: &str) -> bool {
        let before = self.entries.len();
        self.entries.retain(|e| e.id != id);
        let removed = self.entries.len() != before;
        if removed {
            self.deck.forget(id);
        }
        removed
    }

    pub fn entries(&self) -> &[DetailEntry] {
        &self.entries
    }

    /// 开着的详情，按标签顺序。
    pub fn opened(&self) -> impl Iterator<Item = &DetailEntry> {
        self.deck
            .tabs()
            .iter()
            .filter_map(|id| self.get(id.as_str()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opening_a_second_detail_keeps_the_first_tab() {
        let mut deck = DetailDeck::default();
        deck.open(Id::from("a"));
        deck.open(Id::from("b"));
        assert_eq!(deck.tabs(), &[Id::from("a"), Id::from("b")]);
        assert_eq!(deck.displayed(), Some(&Id::from("b")));
    }

    #[test]
    fn reopening_an_open_detail_only_switches_to_it() {
        let mut deck = DetailDeck::default();
        deck.open(Id::from("a"));
        deck.open(Id::from("b"));
        assert!(deck.open(Id::from("a")).is_empty(), "切回去不应卸载任何东西");
        assert_eq!(deck.tabs(), &[Id::from("a"), Id::from("b")]);
        assert_eq!(deck.displayed(), Some(&Id::from("a")));
    }

    #[test]
    fn closing_the_current_tab_falls_back_to_the_neighbour() {
        let mut deck = DetailDeck::default();
        for id in ["a", "b", "c"] {
            deck.open(Id::from(id));
        }
        deck.open(Id::from("b"));
        assert_eq!(deck.close("b"), vec![Id::from("b")]);
        assert_eq!(deck.tabs(), &[Id::from("a"), Id::from("c")]);
        assert_eq!(deck.displayed(), Some(&Id::from("c")), "右邻优先");

        deck.open(Id::from("c"));
        assert_eq!(deck.close_current(), vec![Id::from("c")]);
        assert_eq!(deck.displayed(), Some(&Id::from("a")), "没有右邻就给最后一个");
    }

    #[test]
    fn overflow_evicts_least_recently_used_tab() {
        let mut deck = DetailDeck::with_capacity(2);
        deck.open(Id::from("a"));
        deck.open(Id::from("b"));
        deck.open(Id::from("a"));
        // a 刚用过，b 变成最久没看的那个。
        assert_eq!(deck.open(Id::from("c")), vec![Id::from("b")]);
        assert_eq!(deck.tabs(), &[Id::from("a"), Id::from("c")]);
    }

    #[test]
    fn closing_an_unopened_detail_is_a_no_op() {
        let mut deck = DetailDeck::default();
        assert!(deck.close("a").is_empty());
        assert!(deck.close_current().is_empty());
    }

    #[test]
    fn forget_clears_the_tab() {
        let mut deck = DetailDeck::default();
        deck.open(Id::from("a"));
        deck.open(Id::from("b"));
        deck.forget("b");
        assert_eq!(deck.tabs(), &[Id::from("a")]);
        assert_eq!(deck.displayed(), Some(&Id::from("a")));
    }
}
