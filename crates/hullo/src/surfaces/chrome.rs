use crate::id::Id;
use crate::view::View;

/// 工具轨上的位置。前段贴左，后段贴右（关闭按钮永远在最右）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    Leading,
    Trailing,
}

/// 工具轨条目落在哪一栏的头部。
///
/// 栏位是必需信息：内容头与详情头都会渲染工具轨，同一个条目不该同时出现在两处。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolbarSurface {
    Content,
    Detail,
}

/// 工具轨条目。
///
/// `surface` 决定画在哪个头部；`owner` 为空表示该栏始终显示，否则只在该栏当前条目
/// 与 owner 同名时显示。
pub struct ToolbarEntry {
    pub id: Id,
    pub slot: Slot,
    pub surface: ToolbarSurface,
    pub owner: Option<Id>,
    pub view: View,
}

impl std::fmt::Debug for ToolbarEntry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ToolbarEntry")
            .field("id", &self.id)
            .field("slot", &self.slot)
            .field("surface", &self.surface)
            .field("owner", &self.owner)
            .finish()
    }
}

impl ToolbarEntry {
    /// 内容栏头部的工具按钮。
    pub fn new(id: impl Into<Id>, slot: Slot, view: impl Into<View>) -> Self {
        ToolbarEntry {
            id: id.into(),
            slot,
            surface: ToolbarSurface::Content,
            owner: None,
            view: view.into(),
        }
    }

    pub fn leading(id: impl Into<Id>, view: impl Into<View>) -> Self {
        ToolbarEntry::new(id, Slot::Leading, view)
    }

    pub fn trailing(id: impl Into<Id>, view: impl Into<View>) -> Self {
        ToolbarEntry::new(id, Slot::Trailing, view)
    }

    /// 改为落在详情栏头部。
    pub fn in_detail(mut self) -> Self {
        self.surface = ToolbarSurface::Detail;
        self
    }

    /// 仅当 `owner` 处于显示状态时才出现。
    pub fn owned_by(mut self, owner: impl Into<Id>) -> Self {
        self.owner = Some(owner.into());
        self
    }
}

/// 浮层种类。模态互斥、横幅堆叠——这是刻意的差异，不是缺省。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverlayKind {
    Modal,
    Banner,
}

/// 浮层条目。
pub struct OverlayEntry {
    pub id: Id,
    pub kind: OverlayKind,
    pub view: View,
}

impl std::fmt::Debug for OverlayEntry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OverlayEntry").field("id", &self.id).field("kind", &self.kind).finish()
    }
}

/// 覆盖层注册表：模态唯一、横幅可叠。
#[derive(Default, Debug)]
pub struct OverlayRegistry {
    modals: Vec<OverlayEntry>,
    banners: Vec<OverlayEntry>,
}

impl OverlayRegistry {
    pub fn modal(&mut self, entry: OverlayEntry) -> &mut Self {
        debug_assert!(entry.kind == OverlayKind::Modal);
        self.modals.push(entry);
        self
    }

    pub fn banner(&mut self, entry: OverlayEntry) -> &mut Self {
        debug_assert!(entry.kind == OverlayKind::Banner);
        self.banners.push(entry);
        self
    }

    pub fn active_modal(&self) -> Option<&OverlayEntry> {
        self.modals.last()
    }

    pub fn banners(&self) -> &[OverlayEntry] {
        &self.banners
    }

    pub fn dismiss(&mut self, id: &str) -> bool {
        let m = self.modals.iter().position(|e| e.id == id);
        let b = self.banners.iter().position(|e| e.id == id);
        let mut hit = false;
        if let Some(i) = m {
            self.modals.remove(i);
            hit = true;
        }
        if let Some(i) = b {
            self.banners.remove(i);
            hit = true;
        }
        hit
    }
}

/// 抽屉条目。抽屉是栈式覆盖：新的一层压在旧的一层上，逐层退出。
#[derive(Clone)]
pub struct SheetEntry {
    pub id: Id,
    pub title: String,
    pub trail: Option<View>,
    pub view: View,
    /// 是否由壳画标题条。整页形态的设置页自己画标题，就关掉壳的那一条。
    pub show_header: bool,
}

impl std::fmt::Debug for SheetEntry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SheetEntry").field("id", &self.id).field("title", &self.title).finish()
    }
}

impl SheetEntry {
    pub fn new(id: impl Into<Id>, title: impl Into<String>, view: impl Into<View>) -> Self {
        SheetEntry {
            id: id.into(),
            title: title.into(),
            trail: None,
            view: view.into(),
            show_header: true,
        }
    }

    /// 无标题条：层里的内容自己负责标题与关闭入口。
    pub fn headerless(mut self) -> Self {
        self.show_header = false;
        self
    }

    pub fn trail(mut self, view: impl Into<View>) -> Self {
        self.trail = Some(view.into());
        self
    }
}

#[derive(Default, Debug)]
pub struct SheetRegistry {
    stack: Vec<SheetEntry>,
}

impl SheetRegistry {
    /// 压入一层并返回它的 id，调用方据此逐层退出。
    pub fn push(&mut self, entry: SheetEntry) -> Id {
        let id = entry.id.clone();
        self.stack.push(entry);
        id
    }

    pub fn top(&self) -> Option<&SheetEntry> {
        self.stack.last()
    }

    pub fn pop(&mut self) -> Option<SheetEntry> {
        self.stack.pop()
    }

    pub fn pop_id(&mut self, id: &str) -> bool {
        match self.stack.iter().position(|e| e.id == id) {
            Some(i) => {
                self.stack.truncate(i);
                true
            }
            None => false,
        }
    }

    pub fn depth(&self) -> usize {
        self.stack.len()
    }

    pub fn stack(&self) -> &[SheetEntry] {
        &self.stack
    }
}

/// 浮窗进入方式。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FloaterAnimation {
    Zoom,
    Fade,
    None,
}

/// 浮窗条目。位置由壳持久化为“开放点”：同一会话内记住，重启归位。
pub struct FloaterEntry {
    pub id: Id,
    pub title: String,
    pub width: f32,
    pub height: f32,
    pub animation: FloaterAnimation,
    pub view: View,
}

impl std::fmt::Debug for FloaterEntry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FloaterEntry")
            .field("id", &self.id)
            .field("title", &self.title)
            .field("width", &self.width)
            .field("height", &self.height)
            .finish()
    }
}

impl FloaterEntry {
    pub fn new(
        id: impl Into<Id>,
        title: impl Into<String>,
        width: f32,
        height: f32,
        view: impl Into<View>,
    ) -> Self {
        FloaterEntry {
            id: id.into(),
            title: title.into(),
            width,
            height,
            animation: FloaterAnimation::Zoom,
            view: view.into(),
        }
    }

    pub fn animation(mut self, animation: FloaterAnimation) -> Self {
        self.animation = animation;
        self
    }
}

#[derive(Default, Debug)]
pub struct FloaterRegistry {
    items: Vec<FloaterEntry>,
}

impl FloaterRegistry {
    pub fn add(&mut self, entry: FloaterEntry) -> &mut Self {
        self.items.push(entry);
        self
    }

    pub fn close(&mut self, id: &str) -> bool {
        let before = self.items.len();
        self.items.retain(|e| e.id != id);
        self.items.len() != before
    }

    pub fn items(&self) -> &[FloaterEntry] {
        &self.items
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: &'static str) -> SheetEntry {
        SheetEntry::new(id, id, View::new(|_, _| unreachable!("测试不构造视图实体")))
    }

    #[test]
    fn sheet_is_a_stack_that_pops_one_layer_at_a_time() {
        let mut sheet = SheetRegistry::default();
        sheet.push(entry("a"));
        sheet.push(entry("b"));
        assert_eq!(sheet.depth(), 2);
        assert_eq!(sheet.top().map(|e| e.id.as_str()), Some("b"));
        assert!(sheet.pop().is_some());
        assert_eq!(sheet.top().map(|e| e.id.as_str()), Some("a"));
    }

    #[test]
    fn closing_a_layer_also_drops_everything_above_it() {
        let mut sheet = SheetRegistry::default();
        sheet.push(entry("a"));
        sheet.push(entry("b"));
        sheet.push(entry("c"));
        // 关掉中间那层：它自己与它上面的一起走，底下的留着。
        assert!(sheet.pop_id("b"));
        assert_eq!(sheet.depth(), 1);
        assert_eq!(sheet.top().map(|e| e.id.as_str()), Some("a"));
    }

    #[test]
    fn closing_an_unknown_layer_changes_nothing() {
        let mut sheet = SheetRegistry::default();
        sheet.push(entry("a"));
        assert!(!sheet.pop_id("missing"));
        assert_eq!(sheet.depth(), 1);
    }
}
