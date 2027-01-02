//! hullo-agent：把 hullo 应用接到 gpui-agent 的界面控制面。
//!
//! 接入只在两步：
//!
//! 1. 在 `AppEntry::initialize` 里调用 [`install`]，传入应用名；
//! 2. 以 `agent` feature 构建（`cargo run --features agent`）。
//!
//! 运行期还必须显式打开：`GPUI_AGENT=1` 且 `GPUI_AGENT_TOKEN=<共享令牌>`；
//! 缺任何一个都不监听、不轮询。发布构建默认不编入（feature 默认关），
//! 且 gpui-agent 自身在 release 下还要求 `GPUI_AGENT_ALLOW_RELEASE=1`。
//!
//! 产品自己的内置助手要在运行期操作界面时，用 [`install_with`] 显式给地址与令牌，
//! 或直接用 [`subprocess`] 提供的两行接入（`subprocess::install` + `subprocess::inject_env`）：
//! 都不读 `GPUI_AGENT*` 环境变量，只接受回环地址与非空令牌，地址与令牌只交给受信任的子进程。
//!
//! 语义树由 `hullo::agent::build_tree` 生成（壳的各注册面 + 插件 provider 的节点），
//! 本 crate 只负责协议适配：节点转换、调用表、点击/调用分派、UI 线程排空。

pub mod subprocess;

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use gpui_agent::prelude::*;
use gpui_agent::protocol::host_os;
use gpui_agent::{
    InvokeArg, InvokeArgType, InvokeEffect, InvokeSpec, TreeCache, handle_request_cached,
};
use hullo::agent::{
    AgentArgType, AgentEffect, AgentInvoke, AgentNode, AgentRegistry,
};
use hullo::gpui_kit::App as GpuiApp;
use hullo::{App as HulloApp, ShellHost};

/// 服务端等 UI 线程排空一次请求的上限。
const DRAIN_TIMEOUT: Duration = Duration::from_secs(5);
/// UI 线程排空邮箱的轮询间隔：与帧节拍同量级，控制面空闲时只多一次空检查。
const POLL_INTERVAL: Duration = Duration::from_millis(16);

/// 显式配置的控制面启动参数（产品内置助手用）。
#[derive(Debug, Clone)]
pub struct ControlConfig {
    /// 监听地址。回环地址 + 端口 0 表示由系统挑一个空闲端口。
    pub addr: std::net::SocketAddr,
    /// 共享令牌。回环地址必须给非空令牌。
    pub token: String,
}

/// 已启动的控制面：实际监听地址与所用令牌。
#[derive(Debug, Clone)]
pub struct ControlHandle {
    /// 实际监听地址（端口 0 时这里拿到的是系统分配的端口）。
    pub addr: std::net::SocketAddr,
    /// 本次启动使用的令牌。
    pub token: String,
}

/// 接入控制面。`app_name` 会出现在握手的 `app` 字段与主机发现记录里。
///
/// 未设 `GPUI_AGENT` 时直接返回，不启动任何后台线程；门控拒绝（缺令牌、release
/// 未放行、非回环未授权）时打印原因并返回，不阻断应用启动。
pub fn install(app: &mut HulloApp, app_name: impl Into<String>) {
    let app_name = app_name.into();
    let config = match gpui_agent::from_env() {
        Ok(Some(config)) => config,
        Ok(None) => return,
        Err(err) => {
            eprintln!("hullo-agent: 控制面未启动：{err}");
            return;
        }
    };
    match start(app, app_name.clone(), config.addr, config.token) {
        Ok(addr) => eprintln!("hullo-agent: 控制面已监听 {addr}（app={app_name}）"),
        Err(err) => eprintln!("hullo-agent: 无法监听 {}：{err}", config.addr),
    }
}

/// 按显式配置接入控制面，返回实际监听地址。
///
/// 与 [`install`] 的区别：不读 `GPUI_AGENT*` 环境变量、不受 release 门控限制，
/// 只接受回环地址与非空令牌（由 gpui-agent 的绑定策略把关）。产品内置助手在
/// 运行期自建控制面时用它：地址与令牌只交给受信任的子进程，外部客户端默认拿不到。
pub fn install_with(
    app: &mut HulloApp,
    app_name: impl Into<String>,
    config: ControlConfig,
) -> std::io::Result<ControlHandle> {
    if config.token.trim().is_empty() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "loopback bind requires a non-empty token",
        ));
    }
    gpui_agent::authorize_bind(config.addr, Some(config.token.as_str()), false)
        .map_err(|err| std::io::Error::new(std::io::ErrorKind::InvalidInput, err.to_string()))?;
    let addr = start(app, app_name.into(), config.addr, Some(config.token.clone()))?;
    Ok(ControlHandle {
        addr,
        token: config.token,
    })
}

fn start(
    app: &mut HulloApp,
    app_name: String,
    addr: std::net::SocketAddr,
    token: Option<String>,
) -> std::io::Result<std::net::SocketAddr> {
    let mailbox = AgentMailbox::new();
    let (addr, stop) = gpui_agent::server::spawn_mailbox_named(
        addr,
        token,
        mailbox.clone(),
        DRAIN_TIMEOUT,
        &app_name,
    )?;

    app.on_agent_ready(move |cx, shell, registry| {
        let mailbox = mailbox.clone();
        let stop = stop.clone();
        let app_name = app_name.clone();
        cx.spawn(async move |cx| {
            // 控制面打开期间不让系统把进程按空闲节流：节流会把 16ms 轮询拉长到秒级，
            // 每个请求都要等下一次唤醒。
            let _activity = cx
                .background_executor()
                .prevent_app_nap("hullo-agent control plane");
            let mut cache = TreeCache::new();
            loop {
                if stop.load(Ordering::SeqCst) {
                    break;
                }
                cx.background_executor().timer(POLL_INTERVAL).await;
                if stop.load(Ordering::SeqCst) {
                    break;
                }
                if mailbox.is_empty() {
                    continue;
                }
                for request in mailbox.take() {
                    let request_body = request.request.clone();
                    let (response, quit) = cx.update(|cx| {
                        let mut host = UiHost {
                            app_name: &app_name,
                            shell: shell.clone(),
                            registry: registry.clone(),
                            cx: RefCell::new(cx),
                            quit: false,
                        };
                        let response = handle_request_cached(
                            &mut host,
                            &mut cache,
                            request_body,
                            None,
                            None,
                        );
                        let quit = host.quit;
                        (response, quit)
                    });
                    request.reply(response);
                    if quit {
                        cx.update(|cx| cx.quit());
                        stop.store(true, Ordering::SeqCst);
                        break;
                    }
                }
            }
        })
        .detach();
    });
    Ok(addr)
}

/// UI 线程上的协议宿主：包一层壳意图服务与协议无关语义树。
struct UiHost<'a> {
    app_name: &'a str,
    shell: Rc<dyn ShellHost>,
    registry: Rc<AgentRegistry>,
    cx: RefCell<&'a mut GpuiApp>,
    quit: bool,
}

// SAFETY: `UiHost` 只在 `AsyncApp::update` 闭包里构造、使用并销毁，全程留在 UI 线程；
// `handle_request_cached` 不会把它移交给别的线程。`AgentHost: Send` 约束是给
// `spawn_host`（跨线程共享宿主）准备的，本 crate 只用 mailbox 路径。
unsafe impl Send for UiHost<'_> {}

impl AgentHost for UiHost<'_> {
    fn hello(&self) -> HelloInfo {
        HelloInfo {
            protocol: PROTOCOL_VERSION,
            app: self.app_name.to_string(),
            platform: PlatformKind::Desktop,
            os: host_os(),
            ready: true,
            deliveries: vec![DeliveryMode::Semantic],
            auth: HelloAuth::None,
            bundle_id: None,
            executable: None,
            features: Vec::new(),
            framework: Some("hullo".to_string()),
            device: None,
        }
    }

    fn snapshot(&self) -> UiTree {
        let cx = self.cx.borrow();
        let nodes = self
            .shell
            .agent_snapshot(&**cx)
            .map(|root| vec![to_ui_node(root)])
            .unwrap_or_default();
        UiTree {
            app: self.app_name.to_string(),
            platform: PlatformKind::Desktop,
            ready: true,
            nodes,
            rev: None,
        }
    }

    fn invokes(&self) -> Vec<InvokeSpec> {
        invoke_table(&self.registry)
    }

    fn dispatch(&mut self, op: &Op) -> Result<DispatchResult, String> {
        match op {
            Op::Click {
                target, delivery, ..
            } => {
                if delivery.is_virtual() {
                    return Err(virtual_unavailable(
                        "hullo-agent 只支持 semantic 投递，不合成窗口事件",
                    ));
                }
                let mut cx = self.cx.borrow_mut();
                let app: &mut GpuiApp = &mut **cx;
                match self.shell.agent_click(target, app) {
                    Ok(()) => Ok(DispatchResult::empty()),
                    Err(err) if err.starts_with("not_found") => {
                        let id = resolve_by_name(&self.shell, &*app, target)?;
                        self.shell
                            .agent_click(&id, app)
                            .map(|()| DispatchResult::empty())
                    }
                    Err(err) => Err(err),
                }
            }
            Op::Invoke { name, args } => {
                let mut cx = self.cx.borrow_mut();
                let app: &mut GpuiApp = &mut **cx;
                self.shell
                    .agent_invoke(name, args, app)
                    .map(DispatchResult::json)
            }
            Op::Shutdown => {
                self.quit = true;
                Ok(DispatchResult::empty())
            }
            _ => Err(
                "unsupported_op: hullo-agent 只接受 click、invoke 与 shutdown".to_string(),
            ),
        }
    }
}

/// 节点按 id 找不到时，退一步按可见名解析：只有唯一一个可见且可用的同名节点才受理。
fn resolve_by_name(
    shell: &Rc<dyn ShellHost>,
    app: &GpuiApp,
    target: &str,
) -> Result<String, String> {
    let Some(root) = shell.agent_snapshot(app) else {
        return Err("not_found: the app window is gone".to_string());
    };
    let mut matched = Vec::new();
    collect_by_name(&root, target, &mut matched);
    match matched.len() {
        0 => Err(format!("not_found: no node with id or name `{target}`")),
        1 => Ok(matched.remove(0)),
        count => Err(format!(
            "bad_request: `{target}` matches {count} nodes; pass the node id instead"
        )),
    }
}

fn collect_by_name(node: &AgentNode, name: &str, out: &mut Vec<String>) {
    if node.enabled && node.visible && node.name == name {
        out.push(node.id.clone());
    }
    for child in &node.children {
        collect_by_name(child, name, out);
    }
}

fn to_ui_node(node: AgentNode) -> UiNode {
    let mut ui = UiNode::new(node.id, node.role, node.name);
    ui.value = node.value;
    ui.enabled = node.enabled;
    ui.visible = node.visible;
    ui.states = node.states;
    ui.children = node.children.into_iter().map(to_ui_node).collect();
    ui
}

fn invoke_table(registry: &AgentRegistry) -> Vec<InvokeSpec> {
    let mut specs = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut push = |invoke: AgentInvoke| {
        if !seen.insert(invoke.name.clone()) {
            return;
        }
        specs.push(to_invoke_spec(invoke));
    };
    for invoke in hullo::agent::shell_invokes() {
        push(invoke);
    }
    for provider in registry.providers() {
        for invoke in provider.invokes() {
            push(invoke);
        }
    }
    specs
}

fn to_invoke_spec(invoke: AgentInvoke) -> InvokeSpec {
    let effects: Vec<InvokeEffect> = invoke
        .effects
        .into_iter()
        .map(|effect| match effect {
            AgentEffect::Read => InvokeEffect::Read,
            AgentEffect::Write => InvokeEffect::Write,
            AgentEffect::Exit => InvokeEffect::Exit,
        })
        .collect();
    let mut spec = InvokeSpec::new(invoke.name, invoke.description).with_effects(effects);
    if invoke.idempotent {
        spec = spec.idempotent();
    }
    for arg in invoke.args {
        let ty = match arg.ty {
            AgentArgType::String => InvokeArgType::String,
            AgentArgType::Number => InvokeArgType::Number,
            AgentArgType::Integer => InvokeArgType::Integer,
            AgentArgType::Bool => InvokeArgType::Bool,
            AgentArgType::Object => InvokeArgType::Object,
            AgentArgType::Array => InvokeArgType::Array,
            AgentArgType::Any => InvokeArgType::Any,
        };
        let spec_arg = if arg.required {
            InvokeArg::required(arg.name, ty)
        } else {
            InvokeArg::optional(arg.name, ty)
        };
        spec = spec.with_arg(spec_arg);
    }
    spec
}
