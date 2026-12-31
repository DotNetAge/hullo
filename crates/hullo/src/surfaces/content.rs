use crate::id::Id;
use crate::view::View;
use std::path::{Path, PathBuf};

/// 文件标签的意图：看还是改。
///
/// 看与改是两条路，不是一个开关字段：同一个 md 文件可以同时被「预览」和
/// 「编辑器」两个插件认领，靠意图分开，各自占一格，谁也不顶替谁。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TabIntent {
    View,
    Edit,
}

impl TabIntent {
    pub fn as_str(self) -> &'static str {
        match self {
            TabIntent::View => "view",
            TabIntent::Edit => "edit",
        }
    }
}

/// 打开的东西怎么占地方：由声明方决定，壳只照办。
///
/// - `Shared`：每打开一个就多一格，并排在 Body 顶上的标签带里，互相切。
/// - `Exclusive`：不新增标签，直接顶掉当前这一格——同一时刻只有一个。
///   终端、设置这类「全场只有一个」的面板用它；同一认领者再打开别的文件就是替换。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Placement {
    #[default]
    Shared,
    Exclusive,
}

/// 插件对「某种文件」的认领声明：谁能显示它、怎么造那一格视图。
///
/// 声明期注册，运行期由宿主按路径问认领者要一格。认领只回答两个问题
/// （这个路径你管不管、管的话怎么造视图），不实现标签条、不实现关闭、
/// 不实现状态栏——那些归宿主。
pub struct TabEntry {
    pub id: Id,
    pub order: i32,
    pub intent: TabIntent,
    /// 打开时是并排加一格，还是顶掉当前这格。
    pub placement: Placement,
    pub claims: Box<dyn Fn(&Path) -> bool>,
    pub view: Box<dyn Fn(&Path) -> View>,
}

impl std::fmt::Debug for TabEntry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TabEntry")
            .field("id", &self.id)
            .field("order", &self.order)
            .field("intent", &self.intent)
            .finish()
    }
}

/// 声明一个文件标签认领者。
pub fn tab_entry(
    id: impl Into<Id>,
    intent: TabIntent,
    claims: impl Fn(&Path) -> bool + 'static,
    view: impl Fn(&Path) -> View + 'static,
) -> TabEntry {
    TabEntry {
        id: id.into(),
        order: 0,
        intent,
        placement: Placement::Shared,
        claims: Box::new(claims),
        view: Box::new(view),
    }
}

impl TabEntry {
    /// 改口：打开这个认领者的文件不再加一格，而是顶掉当前那格。
    pub fn exclusive(mut self) -> Self {
        self.placement = Placement::Exclusive;
        self
    }

    pub fn shared(mut self) -> Self {
        self.placement = Placement::Shared;
        self
    }
}

/// 主区域的一个内容条目。同一时刻只有一个活动。
pub struct ContentEntry {
    pub id: Id,
    pub order: i32,
    /// 顶部标题条上显示的名字；`None` 表示内容自绘标题。
    pub title: Option<String>,
    pub view: View,
    /// 这个条目代表的文件。`None` 表示它不是「一个文件」（首页、设置、终端）。
    pub file: Option<PathBuf>,
    /// 文件标签的意图；静态条目为 `None`。
    pub tab: Option<TabIntent>,
    /// 占地方的方式；静态条目默认独占。
    pub placement: Placement,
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
            file: None,
            tab: None,
            placement: Placement::Exclusive,
        }
    }

    /// 这个条目是不是一个文件标签。
    pub fn is_file_tab(&self) -> bool {
        self.file.is_some()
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
    /// 文件标签认领者（声明期注册）。
    tabs: Vec<TabEntry>,
    active: Option<Id>,
    /// 正占着 Body 的独占条目。有值时它盖住 `active`，标签带让位。
    overlay: Option<Id>,
}

impl ContentRegistry {
    pub fn entry(&mut self, entry: ContentEntry) -> &mut Self {
        self.entries.push(entry);
        self
    }

    /// 声明一个文件标签认领者。
    pub fn tab(&mut self, entry: TabEntry) -> &mut Self {
        self.tabs.push(entry);
        self
    }

    /// 打开一个文件标签：已开就切过去，没开就找认领者要一格。
    ///
    /// 返回 `None` 表示没有插件认领这种文件——调用方据此发 `OpenExtension` 通报，
    /// 收集不到接手方再自己出「不支持该文件类型」那一屏。宿主不替插件兜底，
    /// 否则壳里会长出「文件类型」这种业务知识。
    pub fn open_tab(&mut self, path: &Path, intent: TabIntent) -> Option<Id> {
        // 同一个文件、同一意图只该有一格：再打开就切过去。
        if let Some(existing) = self
            .entries
            .iter()
            .find(|e| e.file.as_deref() == Some(path) && e.tab == Some(intent))
        {
            let id = existing.id.clone();
            let placement = existing.placement;
            match placement {
                Placement::Exclusive => self.overlay = Some(id.clone()),
                Placement::Shared => {
                    self.overlay = None;
                    self.active = Some(id.clone());
                }
            }
            return Some(id);
        }

        let mut claimers: Vec<&TabEntry> = self
            .tabs
            .iter()
            .filter(|t| t.intent == intent && (t.claims)(path))
            .collect();
        claimers.sort_by_key(|t| t.order);
        let claimer = claimers.first()?;
        let claimer_id = claimer.id.clone();
        let claimer_order = claimer.order;
        let claimer_placement = claimer.placement;

        let title = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.to_string_lossy().into_owned());
        let view = (claimer.view)(path);

        if claimer_placement == Placement::Exclusive {
            // 独占：同一认领者只留一格。换文件就把这一格换掉，旧格连同它的视图一起丢，
            // 所以 id 每次换一个后缀，壳那边的视图缓存才会跟着重建。
            let stale: Vec<Id> = self
                .entries
                .iter()
                .filter(|e| {
                    e.id.as_str()
                        .starts_with(&format!("{}_exclusive_", claimer_id.as_str()))
                })
                .map(|e| e.id.clone())
                .collect();
            for old in stale {
                self.remove(old.as_str());
            }
            let id = Id::from(format!(
                "{}_exclusive_{}_{}",
                claimer_id.as_str(),
                intent.as_str(),
                path_id_suffix(path)
            ));
            self.entries.push(ContentEntry {
                id: id.clone(),
                order: claimer_order,
                title: Some(title),
                view,
                file: Some(path.to_path_buf()),
                tab: Some(intent),
                placement: Placement::Exclusive,
            });
            self.overlay = Some(id.clone());
            return Some(id);
        }

        let id = Id::from(format!(
            "{}_{}_{}",
            claimer_id.as_str(),
            intent.as_str(),
            path_id_suffix(path)
        ));
        self.entries.push(ContentEntry {
            id: id.clone(),
            order: claimer_order,
            title: Some(title),
            view,
            file: Some(path.to_path_buf()),
            tab: Some(intent),
            placement: Placement::Shared,
        });
        // 打开一个共享标签就得让开独占位，否则新开的文件被独占格盖着看不见。
        self.overlay = None;
        self.active = Some(id.clone());
        Some(id)
    }

    /// 关掉一个文件标签。静态条目也能被移除（行为与 `remove` 相同）。
    pub fn close_file(&mut self, id: &str) -> bool {
        self.remove(id)
    }

    /// 已打开的文件标签，按条目顺序。
    pub fn file_tabs(&self) -> impl Iterator<Item = &ContentEntry> {
        self.entries.iter().filter(|e| e.is_file_tab())
    }

    /// 标签带要画的那些格：文件标签 + 当前活动那一个（哪怕是终端、设置这类非文件条目）。
    ///
    /// 只列文件，是因为非文件内容各有各的入口，混进「打开的文件」里反而说不清。
    pub fn tab_strip_items(&self) -> Vec<(Id, String)> {
        self.entries
            .iter()
            .filter(|e| e.is_file_tab() && e.placement == Placement::Shared)
            .map(|e| {
                (
                    e.id.clone(),
                    e.title.clone().unwrap_or_else(|| e.id.as_str().to_string()),
                )
            })
            .collect()
    }

    /// 文件标签被改名：改条目 id 与标题，保持路径与视图不动。
    ///
    /// 视图是按旧路径造的，改名之后它手里那个路径是旧的；这里只负责把标签
    /// 的身份对上，视图内部要不要跟着换成新路径由认领者自己订阅 `FileRenamed` 决定。
    pub fn retitle_file(&mut self, from: &Path, to: &Path) -> bool {
        let Some(entry) = self
            .entries
            .iter_mut()
            .find(|e| e.file.as_deref() == Some(from))
        else {
            return false;
        };
        entry.file = Some(to.to_path_buf());
        entry.title = Some(
            to.file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| to.to_string_lossy().into_owned()),
        );
        true
    }

    /// 文件已不存在：所有指向它的标签都关掉。
    pub fn forget_file(&mut self, path: &Path) -> usize {
        let ids: Vec<Id> = self
            .entries
            .iter()
            .filter(|e| e.file.as_deref() == Some(path))
            .map(|e| e.id.clone())
            .collect();
        let mut closed = 0;
        for id in ids {
            if self.remove(id.as_str()) {
                closed += 1;
            }
        }
        closed
    }

    /// 切到某一格。条目不存在时忽略并返回 `false`。
    ///
    /// 切共享标签会把独占位让开（不然点了标签画面不动）；切独占条目就盖上。
    pub fn activate(&mut self, id: impl Into<Id>) -> bool {
        let id = id.into();
        let Some(entry) = self.entries.iter().find(|e| e.id == id) else {
            return false;
        };
        match entry.placement {
            Placement::Exclusive => {
                self.overlay = Some(id);
            }
            Placement::Shared => {
                self.overlay = None;
                self.active = Some(id);
            }
        }
        true
    }

    /// 当前正显示的那一格：独占位有东西时是它，否则是活动标签。
    pub fn active(&self) -> Option<&Id> {
        self.overlay.as_ref().or(self.active.as_ref())
    }

    /// 共享标签这边选中的那一格（不看独占位）。
    pub fn selected(&self) -> Option<&Id> {
        self.active.as_ref()
    }

    /// 独占位是不是正盖着。
    pub fn is_overlay(&self) -> bool {
        self.overlay.is_some()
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
        if self.overlay.as_ref().is_some_and(|a| *a == removed.id) {
            self.overlay = None;
        }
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
            .filter(|e| e.placement == Placement::Shared)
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

/// 把路径压成 id 安全的后缀：分隔符与空格等换成 `_` 或 `-`，只留字母数字与 `-_.`。
fn path_id_suffix(path: &Path) -> String {
    let mut out = String::new();
    for ch in path.to_string_lossy().chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch);
        } else if ch == '/' || ch == '\\' {
            out.push('_');
        } else if ch == '.' || ch == '-' || ch == '_' {
            out.push(ch);
        } else {
            out.push('-');
        }
        if out.len() >= 120 {
            break;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dummy_view() -> View {
        View::new(|_, _| unreachable!("单测里不建视图"))
    }

    fn registry_with_md() -> ContentRegistry {
        let mut content = ContentRegistry::default();
        content.entry(ContentEntry::new("home", dummy_view()).title("首页"));
        content.tab(tab_entry(
            "md",
            TabIntent::View,
            |p: &Path| p.extension().is_some_and(|e| e == "md"),
            |_| dummy_view(),
        ));
        content.tab(tab_entry(
            "editor",
            TabIntent::Edit,
            |_| true,
            |_| dummy_view(),
        ));
        content
    }

    #[test]
    fn opening_a_file_without_a_taker_returns_none() {
        let mut content = ContentRegistry::default();
        content.entry(ContentEntry::new("home", dummy_view()).title("首页"));
        assert!(content.open_tab(Path::new("/tmp/a.rs"), TabIntent::View).is_none());
        assert_eq!(content.file_tabs().count(), 0);
    }

    #[test]
    fn opening_the_same_file_twice_only_switches() {
        let mut content = registry_with_md();
        let first = content.open_tab(Path::new("/tmp/readme.md"), TabIntent::View);
        let home = content.active().cloned();
        assert!(first.is_some());
        content.activate(home.unwrap());
        let second = content.open_tab(Path::new("/tmp/readme.md"), TabIntent::View);
        assert_eq!(first, second);
        assert_eq!(content.file_tabs().count(), 1);
    }

    #[test]
    fn view_and_edit_get_separate_tabs() {
        let mut content = registry_with_md();
        let view = content.open_tab(Path::new("/tmp/notes.md"), TabIntent::View);
        let edit = content.open_tab(Path::new("/tmp/notes.md"), TabIntent::Edit);
        assert_ne!(view, edit);
        assert_eq!(content.file_tabs().count(), 2);
    }

    #[test]
    fn renaming_retitles_without_reopening() {
        let mut content = registry_with_md();
        let id = content.open_tab(Path::new("/tmp/old.md"), TabIntent::View).unwrap();
        assert!(content.retitle_file(Path::new("/tmp/old.md"), Path::new("/tmp/new.md")));
        let entry = content.get(id.as_str()).unwrap();
        assert_eq!(entry.title.as_deref(), Some("new.md"));
        assert_eq!(entry.file.as_deref(), Some(Path::new("/tmp/new.md")));
    }

    #[test]
    fn forgetting_a_file_closes_its_tabs() {
        let mut content = registry_with_md();
        content.open_tab(Path::new("/tmp/gone.md"), TabIntent::View);
        content.open_tab(Path::new("/tmp/gone.md"), TabIntent::Edit);
        assert_eq!(content.forget_file(Path::new("/tmp/gone.md")), 2);
        assert_eq!(content.file_tabs().count(), 0);
    }

    #[test]
    fn tab_ids_are_safe_and_distinct_per_intent() {
        let mut content = registry_with_md();
        let view = content.open_tab(Path::new("/tmp/a b/中文.md"), TabIntent::View).unwrap();
        let edit = content.open_tab(Path::new("/tmp/a b/中文.md"), TabIntent::Edit).unwrap();
        for id in [view.as_str(), edit.as_str()] {
            assert!(id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.')));
        }
    }
}
