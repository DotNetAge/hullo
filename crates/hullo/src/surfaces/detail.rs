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

/// 显示位 + 池。
///
/// 显示位唯一：同一时刻只显示一个详情。关闭不是销毁，而是把它推进池；
/// 再次打开时若在池中则原位复活，因此滚动位置、输入中的内容都还在。
/// 池有上限并按最近使用淘汰，被淘汰的条目由壳负责真正卸载。
#[derive(Debug)]
pub struct DetailDeck {
    /// 当前显示的那个。
    displayed: Option<Id>,
    /// 最近使用在前。
    pool: Vec<Id>,
    capacity: usize,
}

impl Default for DetailDeck {
    fn default() -> Self {
        DetailDeck {
            displayed: None,
            pool: Vec::new(),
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
        self.displayed.as_ref()
    }

    pub fn in_pool(&self, id: &str) -> bool {
        self.pool.iter().any(|p| p == id)
    }

    pub fn pool(&self) -> &[Id] {
        &self.pool
    }

    /// 打开一个详情：顶替当前显示位，旧的那个进池。
    /// 返回被淘汰出池、需要真正卸载的条目。
    pub fn open(&mut self, id: Id) -> Vec<Id> {
        if self.displayed.as_ref() == Some(&id) {
            return Vec::new();
        }
        let previous = self.displayed.replace(id.clone());
        self.pool.retain(|p| *p != id);
        if let Some(previous) = previous {
            self.push_pool(previous);
        }
        self.trim()
    }

    /// 关闭当前显示位：它进池而不是销毁。返回被淘汰的条目。
    pub fn close(&mut self) -> Vec<Id> {
        let Some(current) = self.displayed.take() else {
            return Vec::new();
        };
        self.push_pool(current);
        self.trim()
    }

    /// 条目被移除时从两处彻底摘掉。
    pub fn forget(&mut self, id: &str) {
        if self.displayed.as_ref().is_some_and(|d| d == id) {
            self.displayed = None;
        }
        self.pool.retain(|p| p != id);
    }

    fn push_pool(&mut self, id: Id) {
        self.pool.retain(|p| *p != id);
        self.pool.insert(0, id);
    }

    /// 超出容量后从尾部（最久未用）淘汰。
    fn trim(&mut self) -> Vec<Id> {
        if self.pool.len() <= self.capacity {
            return Vec::new();
        }
        self.pool.split_off(self.capacity)
    }
}

/// 详情注册表：条目表 + 显示位。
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn close_pools_instead_of_destroy() {
        let mut deck = DetailDeck::default();
        deck.open(Id::from("a"));
        assert_eq!(deck.displayed(), Some(&Id::from("a")));
        assert!(deck.close().is_empty());
        assert_eq!(deck.displayed(), None);
        assert!(deck.in_pool("a"), "关闭应进池而不是消失");
    }

    #[test]
    fn reopen_reuses_pooled_entry() {
        let mut deck = DetailDeck::default();
        deck.open(Id::from("a"));
        deck.close();
        deck.open(Id::from("a"));
        assert!(deck.pool().is_empty(), "从池取出后不应重复留在池里");
        assert_eq!(deck.displayed(), Some(&Id::from("a")));
    }

    #[test]
    fn opening_another_pushes_previous_into_pool() {
        let mut deck = DetailDeck::default();
        deck.open(Id::from("a"));
        deck.open(Id::from("b"));
        assert_eq!(deck.pool(), &[Id::from("a")]);
    }

    #[test]
    fn overflow_evicts_least_recently_used() {
        let mut deck = DetailDeck::with_capacity(2);
        for id in ["a", "b", "c"] {
            deck.open(Id::from(id));
            deck.close();
        }
        // a 最先入池，容量 2 后被淘汰。
        assert_eq!(deck.pool(), &[Id::from("c"), Id::from("b")]);
        assert!(!deck.in_pool("a"));
    }

    #[test]
    fn forget_clears_both_slots() {
        let mut deck = DetailDeck::default();
        deck.open(Id::from("a"));
        deck.forget("a");
        assert_eq!(deck.displayed(), None);
        assert!(deck.pool().is_empty());
    }
}
