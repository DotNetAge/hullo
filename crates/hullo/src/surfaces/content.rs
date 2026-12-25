use crate::id::Id;
use crate::view::View;

/// 主区域的一个内容条目。同一时刻只有一个活动。
pub struct ContentEntry {
    pub id: Id,
    pub order: i32,
    /// 顶部标题条上显示的名字；`None` 表示内容自绘标题。
    pub title: Option<String>,
    pub view: View,
}

impl std::fmt::Debug for ContentEntry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ContentEntry")
            .field("id", &self.id)
            .field("order", &self.order)
            .field("title", &self.title)
            .finish()
    }
}

impl ContentEntry {
    pub fn new(id: impl Into<Id>, view: impl Into<View>) -> Self {
        ContentEntry {
            id: id.into(),
            order: 0,
            title: None,
            view: view.into(),
        }
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn order(mut self, order: i32) -> Self {
        self.order = order;
        self
    }
}

/// 内容区注册表。活动条目唯一；激活内容不会驱动 Detail（两者互不牵动）。
#[derive(Default, Debug)]
pub struct ContentRegistry {
    entries: Vec<ContentEntry>,
    active: Option<Id>,
}

impl ContentRegistry {
    pub fn entry(&mut self, entry: ContentEntry) -> &mut Self {
        self.entries.push(entry);
        self
    }

    /// 切换活动条目。条目不存在时忽略并返回 `false`。
    pub fn activate(&mut self, id: impl Into<Id>) -> bool {
        let id = id.into();
        if self.entries.iter().any(|e| e.id == id) {
            self.active = Some(id);
            true
        } else {
            false
        }
    }

    pub fn active(&self) -> Option<&Id> {
        self.active.as_ref()
    }

    pub fn get(&self, id: &str) -> Option<&ContentEntry> {
        self.entries.iter().find(|e| e.id == id)
    }

    pub fn active_entry(&self) -> Option<&ContentEntry> {
        let id = self.active.as_ref()?;
        self.get(id.as_str())
    }

    /// 移除条目。若移除的是活动条目，回退到 order 最小的剩余条目。
    pub fn remove(&mut self, id: &str) -> bool {
        let Some(pos) = self.entries.iter().position(|e| e.id == id) else {
            return false;
        };
        let removed = self.entries.remove(pos);
        if self.active.as_ref().is_some_and(|a| *a == removed.id) {
            self.active = None;
            self.fallback_active();
        }
        true
    }

    /// 让活动条目落到 order 最小的那一个。
    pub(crate) fn fallback_active(&mut self) {
        if self.active.as_ref().is_some_and(|a| self.get(a.as_str()).is_some()) {
            return;
        }
        self.active = self
            .entries
            .iter()
            .min_by_key(|e| e.order)
            .map(|e| e.id.clone());
    }

    pub fn ids(&self) -> impl Iterator<Item = &Id> {
        self.entries.iter().map(|e| &e.id)
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}
