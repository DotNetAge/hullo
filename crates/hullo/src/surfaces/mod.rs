pub mod chrome;
pub mod content;
pub mod detail;
pub mod settings;
pub mod sidebar;

pub use chrome::{
    FloaterAnimation, FloaterEntry, FloaterRegistry, OverlayEntry, OverlayKind, OverlayRegistry,
    SheetEntry, SheetRegistry, Slot, ToolbarEntry, ToolbarSurface,
};
pub use content::{tab_entry, ContentEntry, ContentRegistry, TabEntry, TabIntent};
pub use detail::{DetailDeck, DetailEntry, DetailRegistry, WidthMode};
pub use settings::{PrefPage, PrefRow, SettingsRegistry};
pub use sidebar::{
    Badge, Row, RowKind, Section, SectionBody, SidebarContent, SidebarFooterContent, SidebarRegion,
    SidebarRegistry,
};

use crate::id::Id;

/// 工具轨条目表（工具轨在内容区与详情区顶部各有一条）。
#[derive(Default, Debug)]
pub struct ToolbarRegistry {
    entries: Vec<ToolbarEntry>,
}

impl ToolbarRegistry {
    pub fn entry(&mut self, entry: ToolbarEntry) -> &mut Self {
        self.entries.push(entry);
        self
    }

    /// 某一栏某个显示位可见的条目。
    ///
    /// 先按栏位过滤——内容头与详情头各画各的；再按归属过滤：无归属者在该栏恒显，
    /// 有归属者随同名条目出现。
    pub fn visible_in(&self, surface: ToolbarSurface, owner: Option<&Id>) -> Vec<&ToolbarEntry> {
        self.entries
            .iter()
            .filter(|e| e.surface == surface)
            .filter(|e| match &e.owner {
                None => true,
                Some(o) => owner.is_some_and(|cur| o == cur),
            })
            .collect()
    }

    /// 某条栏位上的全部入口，不分归属。面板头部是公共的：谁注册的入口都在这里出现。
    pub fn on_surface(&self, surface: ToolbarSurface) -> Vec<&ToolbarEntry> {
        self.entries.iter().filter(|e| e.surface == surface).collect()
    }

    pub fn remove(&mut self, id: &str) -> bool {
        let before = self.entries.len();
        self.entries.retain(|e| e.id != id);
        self.entries.len() != before
    }

    pub fn entries(&self) -> &[ToolbarEntry] {
        &self.entries
    }
}

/// 八个注册面的总装。壳持有它，插件往里写。
#[derive(Default, Debug)]
pub struct Surfaces {
    pub sidebar: SidebarRegistry,
    pub content: ContentRegistry,
    pub detail: DetailRegistry,
    pub toolbar: ToolbarRegistry,
    pub overlay: OverlayRegistry,
    pub sheet: SheetRegistry,
    pub floater: FloaterRegistry,
    pub settings: SettingsRegistry,
}
