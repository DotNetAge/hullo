use super::Shell;
use super::intent::HostHandle;
use crate::agent::{AgentNode, AgentRegistry};
use crate::error::ShellError;
use crate::id::Id;
use crate::surfaces::RowKind;
use gpui_kit::*;
use serde_json::{Value, json};

impl HostHandle {
    pub(super) fn agent_snapshot_impl(&self, cx: &gpui_kit::App) -> Option<AgentNode> {
        self.shell
            .read_with(cx, |shell, _| {
                let state = shell.state.borrow();
                let registry = shell.services.optional::<AgentRegistry>();
                crate::agent::build_tree(&state.core, registry.as_deref())
            })
            .ok()
    }

    pub(super) fn agent_click_impl(
        &self,
        target: &str,
        cx: &mut gpui_kit::App,
    ) -> Result<(), String> {
        if let Some(id) = target.strip_prefix("sidebar:row:") {
            let id = id.to_string();
            return self.with_shell_ui(cx, |shell, cx| {
                // 先读行信息再放掉借用：动作行回调可能反过来调壳的意图。
                let (kind, on_click) = {
                    let state = shell.state.borrow();
                    let Some((_, row)) = state.core.surfaces.sidebar.row(&id) else {
                        return Err(format!("not_found: no sidebar row `{id}`"));
                    };
                    (row.kind, row.on_click.clone())
                };
                match kind {
                    RowKind::Nav => {
                        shell.on_nav_click(Id::from(id), cx);
                        Ok(())
                    }
                    RowKind::Action => {
                        let Some(on_click) = on_click else {
                            return Err(format!(
                                "unsupported_op: sidebar row `{id}` has no click handler"
                            ));
                        };
                        on_click();
                        shell.notify_all(cx);
                        Ok(())
                    }
                }
            });
        }
        if let Some(id) = target.strip_prefix("content:") {
            let id = id.to_string();
            return self.with_shell_ui(cx, |shell, cx| {
                shell
                    .intent_activate_content(Id::from(id), cx)
                    .map_err(shell_error_text)
            });
        }
        if let Some(id) = target.strip_prefix("detail:") {
            let id = id.to_string();
            return self.with_shell_ui(cx, |shell, cx| {
                shell
                    .intent_open_detail(Id::from(id), cx)
                    .map_err(shell_error_text)
            });
        }
        if let Some(id) = target.strip_prefix("settings:page:") {
            let id = id.to_string();
            return self.with_shell_ui(cx, |shell, cx| {
                shell
                    .intent_open_settings(Some(Id::from(id)), cx)
                    .map_err(shell_error_text)
            });
        }

        // 插件贡献的节点：按节点归属找到 provider，交给它处理。
        let providers = self.agent_registry(cx).map(|registry| registry.providers());
        for provider in providers.into_iter().flatten() {
            if provider
                .nodes()
                .iter()
                .any(|node| node_contains_id(node, target))
            {
                return provider.click(target, cx);
            }
        }
        Err(format!("not_found: no clickable node `{target}`"))
    }

    pub(super) fn agent_invoke_impl(
        &self,
        name: &str,
        args: &Value,
        cx: &mut gpui_kit::App,
    ) -> Result<Value, String> {
        match name {
            "nav.go" => {
                let id = required_str(args, "id", name)?;
                self.with_shell_ui(cx, |shell, cx| {
                    let (is_settings, has_row) = {
                        let state = shell.state.borrow();
                        (
                            state.core.surfaces.settings.page_of(id.as_str()).is_some(),
                            state.core.surfaces.sidebar.row(id.as_str()).is_some(),
                        )
                    };
                    if !is_settings && !has_row {
                        return Err(format!("not_found: no sidebar row `{id}`"));
                    }
                    shell.on_nav_click(Id::from(id.clone()), cx);
                    Ok(json!({ "id": id }))
                })
            }
            "content.activate" => {
                let id = required_str(args, "id", name)?;
                self.with_shell_ui(cx, |shell, cx| {
                    shell
                        .intent_activate_content(Id::from(id.clone()), cx)
                        .map_err(shell_error_text)?;
                    Ok(json!({ "id": id }))
                })
            }
            "content.open_file" => {
                let path = required_str(args, "path", name)?;
                let intent = match optional_str(args, "intent", name)?.as_deref() {
                    None | Some("view") => crate::surfaces::TabIntent::View,
                    Some("edit") => crate::surfaces::TabIntent::Edit,
                    Some(other) => {
                        return Err(format!(
                            "bad_request: invoke `{name}` intent must be `view` or `edit`, got `{other}`"
                        ));
                    }
                };
                self.with_shell_ui(cx, |shell, cx| {
                    let id = shell
                        .intent_open_file_tab(std::path::PathBuf::from(&path), intent, cx)
                        .map_err(|err| match err {
                            ShellError::NotFound(_) => format!(
                                "not_found: no plugin claims `{path}` for {}",
                                intent.as_str()
                            ),
                            other => shell_error_text(other),
                        })?;
                    Ok(json!({
                        "id": id.as_str(),
                        "node": format!("content:{}", id.as_str()),
                        "path": path,
                        "intent": intent.as_str(),
                    }))
                })
            }
            "content.close" => {
                let id = required_str(args, "id", name)?;
                self.with_shell_ui(cx, |shell, cx| {
                    shell
                        .intent_close_file_tab(Id::from(id.clone()), cx)
                        .map_err(shell_error_text)?;
                    Ok(json!({ "id": id }))
                })
            }
            "detail.open" => {
                let id = required_str(args, "id", name)?;
                self.with_shell_ui(cx, |shell, cx| {
                    shell
                        .intent_open_detail(Id::from(id.clone()), cx)
                        .map_err(shell_error_text)?;
                    Ok(json!({ "id": id }))
                })
            }
            "detail.close" => {
                let id = optional_str(args, "id", name)?;
                self.with_shell_ui(cx, |shell, cx| match id {
                    Some(id) => {
                        shell
                            .intent_close_detail_of(Id::from(id.clone()), cx)
                            .map_err(shell_error_text)?;
                        Ok(json!({ "id": id }))
                    }
                    None => {
                        let closed = shell
                            .state
                            .borrow()
                            .core
                            .displayed_detail()
                            .map(|id| id.as_str().to_string());
                        shell.intent_close_detail(cx).map_err(shell_error_text)?;
                        Ok(json!({ "id": closed }))
                    }
                })
            }
            "detail.expand" => self.with_shell_ui(cx, |shell, cx| {
                shell.intent_expand_detail(cx).map_err(shell_error_text)?;
                Ok(json!({ "expanded": true }))
            }),
            "detail.collapse" => self.with_shell_ui(cx, |shell, cx| {
                shell.intent_collapse_detail(cx).map_err(shell_error_text)?;
                Ok(json!({ "expanded": false }))
            }),
            "settings.open" => {
                let page = optional_str(args, "page", name)?;
                self.with_shell_ui(cx, |shell, cx| {
                    shell
                        .intent_open_settings(page.map(Id::from), cx)
                        .map_err(shell_error_text)?;
                    Ok(json!({ "open": true }))
                })
            }
            "settings.close" => self.with_shell_ui(cx, |shell, cx| {
                shell.intent_close_settings(cx);
                Ok(json!({ "open": false }))
            }),
            "settings.page" => {
                let id = required_str(args, "id", name)?;
                self.with_shell_ui(cx, |shell, cx| {
                    shell
                        .intent_select_settings_page(Id::from(id.clone()), cx)
                        .map_err(shell_error_text)?;
                    Ok(json!({ "id": id }))
                })
            }
            "sidebar.toggle_compact" => self.with_shell_ui(cx, |shell, cx| {
                shell.intent_toggle_sidebar_compact(cx);
                let compact = shell.state.borrow().core.layout.sidebar_compact;
                Ok(json!({ "compact": compact }))
            }),
            "sheet.close" => {
                let id = optional_str(args, "id", name)?;
                self.with_shell_ui(cx, |shell, cx| {
                    let target = match id {
                        Some(id) => Id::from(id),
                        None => shell
                            .state
                            .borrow()
                            .core
                            .surfaces
                            .sheet
                            .top()
                            .map(|entry| entry.id.clone())
                            .ok_or_else(|| "not_found: no open sheet".to_string())?,
                    };
                    shell.agent_close_sheet_now(target.clone(), cx);
                    Ok(json!({ "id": target.as_str() }))
                })
            }
            _ => {
                let providers = self.agent_registry(cx).map(|registry| registry.providers());
                for provider in providers.into_iter().flatten() {
                    if provider
                        .invokes()
                        .iter()
                        .any(|invoke| invoke.name == name)
                    {
                        return provider.invoke(name, args, cx);
                    }
                }
                Err(format!("not_found: unknown invoke `{name}`"))
            }
        }
    }

    fn with_shell_ui<R>(
        &self,
        cx: &mut gpui_kit::App,
        f: impl FnOnce(&mut Shell, &mut Context<Shell>) -> Result<R, String>,
    ) -> Result<R, String> {
        self.shell
            .update(cx, f)
            .map_err(|_| "not_found: the app window is gone".to_string())?
    }

    fn agent_registry(&self, cx: &gpui_kit::App) -> Option<std::rc::Rc<AgentRegistry>> {
        self.shell
            .read_with(cx, |shell, _| shell.services.optional::<AgentRegistry>())
            .ok()
            .flatten()
    }
}

impl Shell {
    /// 控制面关抽屉：立即出栈并清缓存，不等滑出动画。
    ///
    /// 滑出收尾由渲染帧驱动（`finish_closing_sheets` 在 `render` 里到点调度），
    /// 而控制面操作时窗口不一定在出帧；对自动化来说状态立即落地比动画重要。
    pub(super) fn agent_close_sheet_now(&mut self, id: Id, cx: &mut Context<Self>) {
        self.anim_epoch += 1;
        let epoch = self.anim_epoch;
        self.sheet_closing
            .insert(id.clone(), (epoch, std::time::Instant::now()));
        self.finish_closing_sheets(vec![(id, epoch)], cx);
    }
}

fn node_contains_id(node: &AgentNode, id: &str) -> bool {
    node.id == id || node.children.iter().any(|child| node_contains_id(child, id))
}

fn shell_error_text(err: ShellError) -> String {
    match err {
        ShellError::NotFound(id) => format!("not_found: `{id}`"),
        ShellError::ShellGone => "not_found: the app window is gone".to_string(),
    }
}

fn required_str(args: &Value, key: &str, invoke: &str) -> Result<String, String> {
    match args.get(key) {
        Some(Value::String(value)) => Ok(value.clone()),
        _ => Err(format!(
            "bad_request: invoke `{invoke}` needs string arg `{key}`"
        )),
    }
}

fn optional_str(args: &Value, key: &str, invoke: &str) -> Result<Option<String>, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(value)) => Ok(Some(value.clone())),
        _ => Err(format!(
            "bad_request: invoke `{invoke}` arg `{key}` must be a string"
        )),
    }
}
