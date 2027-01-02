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
mod settings_panel;
#[cfg(feature = "agent")]
mod agent;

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
    /// 设置行视图按 id 复用：行里有输入框与下拉，每帧重建会把这些状态丢掉。
    pub settings_views: HashMap<Id, AnyView>,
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
    /// 设置面板的焦点：打开即交给它，Esc 才能就近退面板。
    settings_focus: FocusHandle,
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
            settings_views: HashMap::new(),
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
        let shown = state.borrow().core.displayed_detail().is_some();
        let layout = center_layout(
            &sidebar,
            &content,
            &detail,
            span,
            content_span,
            detail_span,
            shown,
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
        *host_slot.borrow_mut() = Some(host.clone());
        #[cfg(feature = "agent")]
        if let Some(registry) = services.optional::<crate::agent::AgentRegistry>() {
            // 意图服务已可用：控制面在这里启动（只登记了回调才走）。
            for hook in registry.take_ready() {
                hook(cx, host.clone(), registry.clone());
            }
        }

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
            settings_focus: cx.focus_handle(),
        }
    }

    pub fn services(&self) -> &ServiceContext {
        &self.services
    }

    /// 把当前宽度档落到中心布局上，并当场画一帧。
    ///
    /// 这套帧协商是 demand-driven 的：意图回调里改完状态后只标脏，
    /// 若没有输入事件把帧唤起来，窗口就停在旧画面（"点了没反应"的真实成因）。
    /// 因此重排在下一个 tick 里做，做完直接 `draw` 一帧把结果落到屏幕上。
    pub(super) fn reflow_now(&self, cx: &mut gpui_kit::App) {
        let Some(handle) = cx.windows().into_iter().next() else {
            return;
        };
        let dock = self.dock.clone();
        let (sidebar, content, detail) = (
            self.sidebar.clone(),
            self.content.clone(),
            self.detail.clone(),
        );
        let state = self.state.clone();
        cx.spawn(async move |cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(16))
                .await;
            let _ = cx.update_window(handle, |view, window, cx| {
                let (s, c, d) = slots(&state.borrow().core);
                let shown = state.borrow().core.displayed_detail().is_some();
                let layout = center_layout(&sidebar, &content, &detail, s, c, d, shown, cx);
                dock.update(cx, |area, cx| area.set_center(layout, window, cx));
                // 根视图必须重建成新的元素树，否则这次 draw 画的还是旧的布局。
                cx.notify(view.entity_id());
                // 只 refresh 不会唤醒平台帧源；插一帧回调把平台向下一次 vsync 排队，
                // 主循环才会真跑一帧 draw+present（window.draw 只建 scene，不提交）。
                window.refresh();
                window.on_next_frame(|_, _| {});
            });
        })
        .detach();
    }

    fn notify_all(&self, cx: &mut Context<Self>) {
        // 壳自己也得重绘：宽度档（详情显隐、占满）的落地在 Shell::render 里，
        // 只通知三个栏会让"关掉详情"变成只改状态、布局一动不动。
        cx.notify();
        self.dock.update(cx, |_, cx| cx.notify());
        self.sidebar.update(cx, |_, cx| cx.notify());
        self.content.update(cx, |_, cx| cx.notify());
        self.detail.update(cx, |_, cx| cx.notify());
    }

    fn settle(&mut self, outcome: IntentOutcome, cx: &mut Context<Self>) {
        if outcome.changed {
            self.notify_all(cx);
            // 任何一次意图落地都当拍重排一次：不能把布局交给 render 的差异检测，
            // 这一帧没走到壳的 render，详情开关就只是改了状态。
            self.reflow_now(cx);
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
