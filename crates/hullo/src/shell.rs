use crate::app::{App as HulloApp, HostSlot};
use crate::host::ShellHost;
use crate::id::Id;
use crate::mediator::ServiceContext;
use crate::state::{IntentOutcome, ShellCore};
use gpui_kit::component::dock::{DockArea, DockSkin};
use gpui_kit::*;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Instant;

mod intent;
mod panels;
mod render;

use self::intent::HostHandle;
use self::panels::{ContentPanel, DetailPanel, SidebarPanel};
use self::render::{center_layout, slots};

gpui_kit::actions!(hullo, [CloseTopSheet]);

/// 壳共享的运行期状态。
///
/// 三栏各自是独立实体（Dock 要求面板为实体），状态不能挂在某一栏上；
/// 因此放在 `Rc<RefCell<..>>` 里由三栏共读，写只发生在事件处理阶段。
pub(crate) struct UiState {
    pub core: ShellCore,
    pub detail_views: HashMap<Id, AnyView>,
    pub content_views: HashMap<Id, AnyView>,
    /// 工具栏条目视图按 id 复用：条目自身的状态（选中态等）必须跨帧稳定，
    /// 每帧重建新实体则按钮永远停在初值。
    pub toolbar_views: HashMap<Id, AnyView>,
    /// 侧栏自定义节视图按 id 复用，理由同上。
    pub section_views: HashMap<Id, AnyView>,
}

pub(crate) type Shared = Rc<RefCell<UiState>>;

/// 壳：固定母版 + 编排状态 + Dock 布局。
pub struct Shell {
    state: Shared,
    services: ServiceContext,
    /// 视图侧持有的意图服务槽；壳在 Drop 时清空，避免悬空。
    host_slot: HostSlot,
    dock: Entity<DockArea>,
    sidebar: Entity<SidebarPanel>,
    content: Entity<ContentPanel>,
    detail: Entity<DetailPanel>,
    /// 当前 Dock 布局里侧栏所占的宽度；宽度档一变就重建一次中心布局。
    applied_sidebar_span: f32,
    /// 当前 Dock 布局里详情所占的宽度；占满与恢复也走同一条重建路径。
    applied_content_span: f32,
    applied_detail_span: f32,
    /// 已经建过实体的 Sheet 层（正文与可选底栏），按 id 复用，避免每帧重建丢状态。
    sheet_views: HashMap<Id, (AnyView, Option<AnyView>)>,
    /// Sheet 层的打开代次：动画元素按代次命名，fresh 重开必然换代次、必然重放动画。
    sheet_epochs: HashMap<Id, u64>,
    /// 动画代次计数器：打开与关闭共用一条单调轴，保证代次永不复用。
    anim_epoch: u64,
    /// 滑出动画中的层：id → (关闭代次, 出栈截止时刻)。到点后由渲染帧驱动真正出栈。
    sheet_closing: HashMap<Id, (u64, Instant)>,
}

impl Shell {
    pub fn new(app: HulloApp, window: &mut Window, cx: &mut Context<Self>) -> Self {
        // Esc 关最上层 Sheet（栈式抽屉的退出键，快达真值：详情/编辑表单 Esc 逐层退出）。
        cx.bind_keys([gpui_kit::gpui::KeyBinding::new("escape", CloseTopSheet, None)]);
        let (core, services, host_slot) = app.into_parts();
        let state: Shared = Rc::new(RefCell::new(UiState {
            core,
            detail_views: HashMap::new(),
            content_views: HashMap::new(),
            toolbar_views: HashMap::new(),
            section_views: HashMap::new(),
        }));

        let weak = cx.entity().downgrade();
        let sidebar = cx.new(|cx| SidebarPanel::new(state.clone(), weak.clone(), cx));
        let content = cx.new(|cx| ContentPanel::new(state.clone(), cx));
        let detail = cx.new(|cx| DetailPanel::new(state.clone(), weak.clone(), cx));

        let (dock, skin) = DockSkin::dock_area("hullo-main", Some(1), window, &mut *cx);
        // 母版不带 tab 条、不带关闭按钮。
        skin.set_close_button_visible(false, &mut *cx);
        skin.set_toggle_button_visible(false, &mut *cx);

        let (span, content_span, detail_span) = slots(&state.borrow().core);
        let layout = center_layout(
            &sidebar,
            &content,
            &detail,
            span,
            content_span,
            detail_span,
            cx,
        );
        dock.update(cx, |area, cx| {
            area.set_center(layout, window, cx);
            // 锁住的只是重排；分隔条拖宽仍然可用。
            area.set_locked(true, window, cx);
        });

        let host: Rc<dyn ShellHost> = Rc::new(HostHandle {
            shell: cx.entity().downgrade(),
        });
        if let Err(err) = services.provide_shell_host(host.clone()) {
            eprintln!("hullo: {err}");
        }
        // 槽与壳同时存在：视图在装配期拿到槽，壳建好后即可调用。
        *host_slot.borrow_mut() = Some(host);

        Shell {
            state,
            services,
            host_slot,
            dock,
            sidebar,
            content,
            detail,
            applied_sidebar_span: span,
            applied_content_span: content_span,
            applied_detail_span: detail_span,
            sheet_views: HashMap::new(),
            sheet_epochs: HashMap::new(),
            anim_epoch: 0,
            sheet_closing: HashMap::new(),
        }
    }

    pub fn services(&self) -> &ServiceContext {
        &self.services
    }

    fn notify_all(&self, cx: &mut Context<Self>) {
        self.sidebar.update(cx, |_, cx| cx.notify());
        self.content.update(cx, |_, cx| cx.notify());
        self.detail.update(cx, |_, cx| cx.notify());
    }

    fn settle(&mut self, outcome: IntentOutcome, cx: &mut Context<Self>) {
        if outcome.changed {
            self.notify_all(cx);
        }
    }
}

/// 从栏内回调发起意图。
///
/// 栏是实体，回调发生时它正在被更新；壳执行意图后要广播刷新，会再次更新这一栏，
/// 同步调用就会撞上“实体正在被更新”。因此把整段意图推迟到本轮 effect 结束时执行：
/// 那时栏已从栈上退出，广播安全，意图语义也不变（仍是一次同步状态变更，只是晚一拍）。
fn deferred(
    shell: WeakEntity<Shell>,
    cx: &mut gpui_kit::App,
    f: impl FnOnce(&mut Shell, &mut Context<Shell>) + 'static,
) {
    cx.defer(move |cx| {
        if let Err(err) = shell.update(cx, |shell, cx| f(shell, cx)) {
            eprintln!("hullo: 壳已销毁，意图丢弃（{err}）");
        }
    });
}

impl Drop for Shell {
    fn drop(&mut self) {
        self.host_slot.borrow_mut().take();
    }
}
