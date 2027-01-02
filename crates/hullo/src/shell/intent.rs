use super::{Shell, deferred};
use crate::error::ShellError;
use crate::host::ShellHost;
use crate::id::Id;
use crate::surfaces::chrome::SheetEntry;
use crate::ui;
use gpui_kit::*;
use std::time::Instant;

impl Shell {
    // ---- 意图（ShellHost 的落地实现） ----

    pub(super) fn intent_open_detail(&mut self, id: Id, cx: &mut Context<Self>) -> Result<(), ShellError> {
        let outcome = self.state.borrow_mut().core.open_detail(id)?;
        self.settle(outcome, cx);
        Ok(())
    }

    pub(super) fn intent_close_detail(&mut self, cx: &mut Context<Self>) -> Result<(), ShellError> {
        let outcome = self.state.borrow_mut().core.close_detail();
        self.settle(outcome, cx);
        Ok(())
    }

    /// 关掉指定的那一个详情标签，其他标签不受影响。
    pub(super) fn intent_close_detail_of(
        &mut self,
        id: Id,
        cx: &mut Context<Self>,
    ) -> Result<(), ShellError> {
        let outcome = self.state.borrow_mut().core.close_detail_of(id);
        self.settle(outcome, cx);
        Ok(())
    }

    /// 打开一个文件标签；没人认领时返回 `NotFound`，让调用方去通报。
    pub(super) fn intent_open_file_tab(
        &mut self,
        path: std::path::PathBuf,
        intent: crate::surfaces::TabIntent,
        cx: &mut Context<Self>,
    ) -> Result<Id, ShellError> {
        let opened = self.state.borrow_mut().core.open_file_tab(&path, intent);
        let Some(id) = opened else {
            return Err(ShellError::NotFound(Id::from(
                path.to_string_lossy().into_owned(),
            )));
        };
        // 新格要建实体、旧格要换下：这一帧就得重画。
        cx.notify();
        Ok(id)
    }

    pub(super) fn intent_close_file_tab(
        &mut self,
        id: Id,
        cx: &mut Context<Self>,
    ) -> Result<(), ShellError> {
        let outcome = self.state.borrow_mut().core.close_file_tab(id.as_str())?;
        self.settle(outcome, cx);
        Ok(())
    }

    pub(super) fn intent_retitle_file_tab(
        &mut self,
        from: std::path::PathBuf,
        to: std::path::PathBuf,
        cx: &mut Context<Self>,
    ) -> Result<(), ShellError> {
        if self.state.borrow_mut().core.retitle_file_tab(&from, &to) {
            cx.notify();
        }
        Ok(())
    }

    pub(super) fn intent_forget_file_tabs(
        &mut self,
        path: std::path::PathBuf,
        cx: &mut Context<Self>,
    ) -> Result<(), ShellError> {
        if self.state.borrow_mut().core.forget_file_tabs(&path) > 0 {
            cx.notify();
        }
        Ok(())
    }

    pub(super) fn intent_collapse_detail(&mut self, cx: &mut Context<Self>) -> Result<(), ShellError> {        let outcome = self.state.borrow_mut().core.collapse_detail();
        let changed = outcome.changed;
        self.settle(outcome, cx);
        // 恢复缺省宽也是一档宽度切换。
        if changed {
            cx.notify();
        }
        Ok(())
    }

    pub(super) fn intent_expand_detail(&mut self, cx: &mut Context<Self>) -> Result<(), ShellError> {
        let outcome = self.state.borrow_mut().core.expand_detail();
        let changed = outcome.changed;
        self.settle(outcome, cx);
        // 占满是一档宽度，中心布局得跟着重建一次。
        if changed {
            cx.notify();
        }
        Ok(())
    }

    /// 关掉某一层 Sheet 及其上面的层，并清掉对应的视图缓存。
    ///
    /// 意图是"已受理"：栈截断完、缓存清完、再通知重绘，才是"已生效"。
    /// 关掉最上层 Sheet（Esc 语义）：栈顶出栈 + 视图缓存清理。
    ///
    /// Esc 连关多层时逐层排队：正在滑出的层不再受理，从栈顶向下找第一个
    /// 静止的层标记关闭；各层到点各自出栈，重复按键与连击一律无害。
    pub(super) fn intent_close_sheet_top(&mut self, cx: &mut Context<Self>) {
        let top = self
            .state
            .borrow()
            .core
            .surfaces
            .sheet
            .stack()
            .iter()
            .rev()
            .find(|entry| !self.sheet_closing.contains_key(&entry.id))
            .map(|entry| entry.id.clone());
        if let Some(id) = top {
            self.intent_close_sheet(id, cx);
        }
    }

    /// 关掉某一层 Sheet：先标记进入滑出动画，到点后由渲染帧真正出栈并清缓存。
    ///
    /// 意图是"已受理"：栈截断、缓存清理发生在动画收尾（`finish_closing_sheets`）。
    /// 已在滑出中的层幂等返回——关闭钮连点、Esc 连击、代码重复意图都不再受理。
    pub(crate) fn intent_close_sheet(&mut self, id: Id, cx: &mut Context<Self>) {
        if self.sheet_closing.contains_key(&id) {
            return;
        }
        let exists = self
            .state
            .borrow()
            .core
            .surfaces
            .sheet
            .stack()
            .iter()
            .any(|entry| entry.id == id);
        if !exists {
            return;
        }
        self.anim_epoch += 1;
        let epoch = self.anim_epoch;
        self.sheet_closing
            .insert(id, (epoch, Instant::now() + ui::SHEET_ANIM));
        cx.notify();
    }

    /// 滑出动画到点后的真正出栈：按代次校验，过期指令（重开/截断）自动失效。
    ///
    /// 渲染期只读不进栈，出栈推到本轮 effect 末尾执行；pop_id 对已不存在的
    /// id 天然幂等，重复调用无害。
    pub(super) fn finish_closing_sheets(&mut self, due: Vec<(Id, u64)>, cx: &mut Context<Self>) {
        let mut popped = false;
        for (id, epoch) in due {
            let still_closing =
                matches!(self.sheet_closing.get(&id), Some((due_epoch, _)) if *due_epoch == epoch);
            if !still_closing {
                continue;
            }
            self.sheet_closing.remove(&id);
            if self.state.borrow_mut().core.surfaces.sheet.pop_id(id.as_str()) {
                popped = true;
            }
        }
        if popped {
            let alive: std::collections::HashSet<Id> = self
                .state
                .borrow()
                .core
                .surfaces
                .sheet
                .stack()
                .iter()
                .map(|entry| entry.id.clone())
                .collect();
            self.sheet_views.retain(|key, _| alive.contains(key));
            self.sheet_epochs.retain(|key, _| alive.contains(key));
            self.sheet_closing.retain(|key, _| alive.contains(key));
            cx.notify();
        }
    }

    /// 压入一层 Sheet（fresh 语义）：同 id 已在栈中时旧层出栈、视图缓存清掉、新层重压——
    /// 单据详情/编辑表单每次打开都是全新实例，打开方负责回填真值。
    fn intent_open_sheet(&mut self, entry: SheetEntry, cx: &mut Context<Self>) {
        self.state.borrow_mut().core.surfaces.sheet.pop_id(entry.id.as_str());
        let id = self.state.borrow_mut().core.surfaces.sheet.push(entry);
        self.sheet_views.remove(&id);
        // fresh 重开若正压在滑出中的旧层上：取消关闭登记，旧出栈指令按代次自然失效。
        self.sheet_closing.remove(&id);
        self.anim_epoch += 1;
        self.sheet_epochs.insert(id.clone(), self.anim_epoch);
        cx.notify();
    }

    // ---- 设置面板：开合与当前页（DESIGN-SURFACES §10.3） ----

    /// 打开设置面板。`page` 给了就先翻到那一页，没给就停在上次那一页（首开取第一页）。
    pub(super) fn intent_open_settings(
        &mut self,
        page: Option<Id>,
        cx: &mut Context<Self>,
    ) -> Result<(), ShellError> {
        let outcome = {
            let mut state = self.state.borrow_mut();
            state.core.open_settings(page)?
        };
        if outcome.changed {
            // 每次打开都重放一次入场：代次前进，动画元素按代次命名才不会被复用成静止。
            self.anim_epoch += 1;
            self.notify_all(cx);
            cx.notify();
        }
        Ok(())
    }

    pub(super) fn intent_close_settings(&mut self, cx: &mut Context<Self>) {
        let outcome = {
            let mut state = self.state.borrow_mut();
            state.core.close_settings()
        };
        if outcome.changed {
            self.notify_all(cx);
        }
    }

    pub(super) fn intent_select_settings_page(
        &mut self,
        id: Id,
        cx: &mut Context<Self>,
    ) -> Result<(), ShellError> {
        let outcome = {
            let mut state = self.state.borrow_mut();
            state.core.select_settings_page(id)?
        };
        if outcome.changed {
            // 翻页不重建窗口布局，只重画面板：不用走 notify_all 那套重排。
            cx.notify();
        }
        Ok(())
    }

    pub(super) fn intent_activate_content(&mut self, id: Id, cx: &mut Context<Self>) -> Result<(), ShellError> {        let outcome = self.state.borrow_mut().core.activate_content(id)?;
        self.settle(outcome, cx);
        Ok(())
    }

    pub(super) fn intent_toggle_sidebar_compact(&mut self, cx: &mut Context<Self>) {
        self.state
            .borrow_mut()
            .core
            .layout
            .toggle_sidebar_compact();
        self.notify_all(cx);
        // 宽度档变了，中心布局得跟着重建一次，而重建时机由 Shell 自己的 render 决定。
        cx.notify();
    }

    /// 点击导航行：切换选中，并联动同名内容、同名详情或同名设置页。
    ///
    /// 这是壳提供的一条便利规则，不是契约；需要更细的控制时用 `ShellHost`。
    /// 设置页也在这一条规则里：行 id 与 `PrefPage` id 同名即打开设置面板，
    /// 点别的行则顺手关掉——设置面板是临时面，不是常驻栏。
    pub(super) fn on_nav_click(&mut self, id: Id, cx: &mut Context<Self>) {
        let opened_settings = {
            let mut state = self.state.borrow_mut();
            let is_settings = state.core.surfaces.settings.page_of(id.as_str()).is_some();
            if is_settings {
                // 设置是临时面板，不是一处「内容」：不动侧栏选中项，
                // 否则关掉面板后高亮还赖在「设置」上，与右侧显示的内容对不上。
                let outcome = state.core.open_settings(Some(id)).ok();
                outcome.map(|outcome| outcome.changed).unwrap_or(false)
            } else {
                let has_content = state.core.surfaces.content.get(id.as_str()).is_some();
                let has_detail = state.core.surfaces.detail.get(id.as_str()).is_some();
                state.core.surfaces.sidebar.select(id.clone());
                state.core.close_settings();
                if has_content {
                    state.core.activate_content(id.clone()).ok();
                }
                if has_detail {
                    state.core.open_detail(id).ok();
                }
                false
            }
        };
        if opened_settings {
            // 每次开设置都重放一次入场动画：代次前进，动画元素按代次命名。
            self.anim_epoch += 1;
        }
        self.notify_all(cx);
    }
}

pub(super) struct HostHandle {
    pub(super) shell: WeakEntity<Shell>,
}

impl HostHandle {
    fn with_shell<R>(
        &self,
        cx: &mut gpui_kit::App,
        f: impl FnOnce(&mut Shell, &mut Context<Shell>) -> R,
    ) -> Result<R, ShellError> {
        self.shell.update(cx, f).map_err(|_| ShellError::ShellGone)
    }
}

impl ShellHost for HostHandle {
    fn open_detail(&self, id: Id, cx: &mut gpui_kit::App) -> Result<(), ShellError> {
        self.with_shell(cx, |shell, cx| shell.intent_open_detail(id, cx))?
    }

    fn close_detail(&self, cx: &mut gpui_kit::App) -> Result<(), ShellError> {
        self.with_shell(cx, |shell, cx| shell.intent_close_detail(cx))?
    }

    fn close_detail_of(&self, id: Id, cx: &mut gpui_kit::App) -> Result<(), ShellError> {
        self.with_shell(cx, |shell, cx| shell.intent_close_detail_of(id, cx))?
    }

    fn collapse_detail(&self, cx: &mut gpui_kit::App) -> Result<(), ShellError> {
        self.with_shell(cx, |shell, cx| shell.intent_collapse_detail(cx))?
    }

    fn expand_detail(&self, cx: &mut gpui_kit::App) -> Result<(), ShellError> {
        self.with_shell(cx, |shell, cx| shell.intent_expand_detail(cx))?
    }

    fn open_sheet(&self, entry: SheetEntry, cx: &mut gpui_kit::App) -> Result<(), ShellError> {
        deferred(self.shell.clone(), cx, move |shell, cx| {
            shell.intent_open_sheet(entry, cx);
        });
        Ok(())
    }

    fn close_sheet(&self, id: Id, cx: &mut gpui_kit::App) -> Result<(), ShellError> {
        deferred(self.shell.clone(), cx, move |shell, cx| {
            shell.intent_close_sheet(id, cx);
        });
        Ok(())
    }

    fn activate_content(&self, id: Id, cx: &mut gpui_kit::App) -> Result<(), ShellError> {
        self.with_shell(cx, |shell, cx| shell.intent_activate_content(id, cx))?
    }

    fn open_file_tab(
        &self,
        path: std::path::PathBuf,
        intent: crate::surfaces::TabIntent,
        cx: &mut gpui_kit::App,
    ) -> Result<Id, ShellError> {
        self.with_shell(cx, |shell, cx| {
            shell.intent_open_file_tab(path, intent, cx)
        })?
    }

    fn close_file_tab(&self, id: Id, cx: &mut gpui_kit::App) -> Result<(), ShellError> {
        self.with_shell(cx, |shell, cx| shell.intent_close_file_tab(id, cx))?
    }

    fn retitle_file_tab(
        &self,
        from: std::path::PathBuf,
        to: std::path::PathBuf,
        cx: &mut gpui_kit::App,
    ) -> Result<(), ShellError> {
        self.with_shell(cx, |shell, cx| shell.intent_retitle_file_tab(from, to, cx))?
    }

    fn forget_file_tabs(
        &self,
        path: std::path::PathBuf,
        cx: &mut gpui_kit::App,
    ) -> Result<(), ShellError> {
        self.with_shell(cx, |shell, cx| shell.intent_forget_file_tabs(path, cx))?
    }

    fn toggle_sidebar_compact(&self, cx: &mut gpui_kit::App) -> Result<(), ShellError> {
        self.with_shell(cx, |shell, cx| shell.intent_toggle_sidebar_compact(cx))
    }

    fn open_settings(
        &self,
        page: Option<Id>,
        cx: &mut gpui_kit::App,
    ) -> Result<(), ShellError> {
        self.with_shell(cx, |shell, cx| shell.intent_open_settings(page, cx))?
    }

    fn close_settings(&self, cx: &mut gpui_kit::App) -> Result<(), ShellError> {
        self.with_shell(cx, |shell, cx| shell.intent_close_settings(cx))
    }

    fn select_settings_page(&self, id: Id, cx: &mut gpui_kit::App) -> Result<(), ShellError> {
        self.with_shell(cx, |shell, cx| shell.intent_select_settings_page(id, cx))?
    }

    fn displayed_detail(&self, cx: &gpui_kit::App) -> Option<Id> {
        self.shell
            .read_with(cx, |shell, _| {
                shell.state.borrow().core.displayed_detail().cloned()
            })
            .ok()
            .flatten()
    }

    #[cfg(feature = "agent")]
    fn agent_snapshot(&self, cx: &gpui_kit::App) -> Option<crate::agent::AgentNode> {
        self.agent_snapshot_impl(cx)
    }

    #[cfg(feature = "agent")]
    fn agent_click(&self, target: &str, cx: &mut gpui_kit::App) -> Result<(), String> {
        self.agent_click_impl(target, cx)
    }

    #[cfg(feature = "agent")]
    fn agent_invoke(
        &self,
        name: &str,
        args: &serde_json::Value,
        cx: &mut gpui_kit::App,
    ) -> Result<serde_json::Value, String> {
        self.agent_invoke_impl(name, args, cx)
    }
}
