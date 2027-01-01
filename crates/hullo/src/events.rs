//! 事件总线。
//!
//! 插件之间不互相持有句柄：发布方只管把"发生了什么"投进总线，关心这件事的插件
//! 自己按名字订阅。**事件只有一种形态**——`Event { name, context }`，不按类型分派，
//! 也不要求为每个事件定义一个类型：名字由发布方自己定，上下文是任意 `'static` 值。
//!
//! 与 [`crate::mediator`] 的分工：中介者是**取用**——我要一个能力，拿它来调；
//! 总线是**通知**——这件事发生了，谁在意谁处理。前者是同步请求-应答，后者是一对多广播，
//! 发布方不知道也不该知道谁在听。
//!
//! 分派在发布方线程同步完成：处理函数拿 `&mut App`，因此可以在里面 `entity.update(cx, ..)`
//! 触发重绘，也可以在处理过程中再发事件（发布时会先拷贝一份订阅者名单，递归发布不会撞借用）。

use gpui_kit::App as GpuiApp;
use std::any::Any;
use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::{Rc, Weak};

/// 通配订阅：用来做事件监控台、日志面板这类只观察、不参与业务分派的地方。
pub const ANY: &str = "*";

/// 一件发生过的事：名字 + 可选上下文。
///
/// 名字是契约，由发布方定义（建议 `域.动作`，如 `explorer.open`、`editor.saved`），
/// 描述"发生了什么"，不写接收方。上下文就是给接收方的参数，任意 `'static` 值，
/// 接收方用 [`Event::context`] 按类型取回；不需要参数就不带。
pub struct Event {
    name: Cow<'static, str>,
    context: Option<Rc<dyn Any>>,
}

impl Event {
    /// 只有名字、不带参数的事件。
    pub fn new(name: impl Into<Cow<'static, str>>) -> Self {
        Self {
            name: name.into(),
            context: None,
        }
    }

    /// 带一份上下文，接收方用 [`Event::context`] 按类型取。
    ///
    /// 多个接收方共享同一份上下文（`Rc`），所以放进来的值不必实现 `Clone`。
    pub fn with<T: 'static>(mut self, context: T) -> Self {
        self.context = Some(Rc::new(context));
        self
    }

    /// 上下文已经是 `Rc` 时用它，省一层包装。
    pub fn with_context(mut self, context: Rc<dyn Any>) -> Self {
        self.context = Some(context);
        self
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn has_context(&self) -> bool {
        self.context.is_some()
    }

    /// 按类型借出上下文；类型不对或没带上下文都返回 `None`。
    pub fn context<T: 'static>(&self) -> Option<&T> {
        self.context.as_ref()?.downcast_ref::<T>()
    }

    /// 拿一份上下文的所有权副本（`Rc` 加一次引用），适合要存下来慢慢用的接收方。
    pub fn context_rc<T: 'static>(&self) -> Option<Rc<T>> {
        self.context.as_ref()?.clone().downcast::<T>().ok()
    }
}

impl std::fmt::Debug for Event {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Event")
            .field("name", &self.name)
            .field("has_context", &self.context.is_some())
            .finish()
    }
}

type Handler = Rc<dyn Fn(&Event, &mut GpuiApp)>;

#[derive(Default)]
struct Inner {
    next: u64,
    /// 按名字分派；每个订阅各占一个自增号，注销按号摘除。
    named: HashMap<String, HashMap<u64, Handler>>,
    /// 通配订阅者，永远最后收到。
    any: HashMap<u64, Handler>,
}

/// 订阅凭据。丢掉即退订——插件被卸载时不需要额外记账。
///
/// 总线已经销毁时退订是无操作：句柄本身不延长总线寿命（持的是 `Weak`）。
pub struct Subscription {
    inner: Weak<RefCell<Inner>>,
    key: Option<String>,
    id: u64,
}

impl Subscription {
    /// 主动退订，等价于丢掉这个值。
    pub fn cancel(self) {
        drop(self);
    }
}

impl Drop for Subscription {
    fn drop(&mut self) {
        let Some(inner) = self.inner.upgrade() else {
            return;
        };
        let mut inner = inner.borrow_mut();
        match &self.key {
            Some(name) => {
                if let Some(by_id) = inner.named.get_mut(name) {
                    by_id.remove(&self.id);
                    if by_id.is_empty() {
                        inner.named.remove(name);
                    }
                }
            }
            None => {
                inner.any.remove(&self.id);
            }
        }
    }
}

/// 事件总线。以服务形式登记在 [`crate::mediator::ServiceContext`] 里，
/// 插件在 `declare`/`mount` 取它，不需要互相认识。
#[derive(Clone, Default)]
pub struct Events {
    inner: Rc<RefCell<Inner>>,
}

impl Events {
    pub fn new() -> Self {
        Self::default()
    }

    /// 按名字订阅；名字传 [`ANY`] 则收到所有事件，且总是最后收到。
    ///
    /// 名字拼错不会报错——这是名字式契约的代价；发布方可以用
    /// [`Events::has_subscribers`] 自查，调试期还可以看 [`Events::emit`] 的返回值。
    pub fn on(
        &self,
        name: impl Into<Cow<'static, str>>,
        handler: impl Fn(&Event, &mut GpuiApp) + 'static,
    ) -> Subscription {
        let name = name.into();
        let handler: Handler = Rc::new(handler);
        let mut inner = self.inner.borrow_mut();
        let id = inner.next;
        inner.next += 1;
        if name == ANY {
            inner.any.insert(id, handler);
            return Subscription {
                inner: Rc::downgrade(&self.inner),
                key: None,
                id,
            };
        }
        let key = name.to_string();
        inner
            .named
            .entry(key.clone())
            .or_default()
            .insert(id, handler);
        Subscription {
            inner: Rc::downgrade(&self.inner),
            key: Some(key),
            id,
        }
    }

    /// 发布事件，同步分派给当前所有订阅者。返回处理函数被调用的个数。
    ///
    /// 先拷名单再逐个调用：处理函数里再发布、再订阅都不会撞上借用冲突。
    /// 按名字订阅的人先收到，通配订阅者最后收到。
    pub fn emit(&self, event: &Event, cx: &mut GpuiApp) -> usize {
        let (named, any): (Vec<Handler>, Vec<Handler>) = {
            let inner = self.inner.borrow();
            let named = inner
                .named
                .get(event.name())
                .map(|by_id| by_id.values().cloned().collect())
                .unwrap_or_default();
            let any = inner.any.values().cloned().collect();
            (named, any)
        };
        let total = named.len() + any.len();
        for handler in named.iter().chain(any.iter()) {
            handler(event, cx);
        }
        total
    }

    /// 这个名字当前的订阅数（不含通配订阅者），供诊断与启动自检。
    pub fn subscriber_count(&self, name: &str) -> usize {
        let inner = self.inner.borrow();
        inner.named.get(name).map(|by_id| by_id.len()).unwrap_or(0)
    }

    /// 有没有人关心这个名字的事件（通配订阅者也算）。发布方可以据此决定要不要准备上下文。
    pub fn has_subscribers(&self, name: &str) -> bool {
        let inner = self.inner.borrow();
        inner.named.get(name).is_some_and(|by_id| !by_id.is_empty()) || !inner.any.is_empty()
    }
}

impl std::fmt::Debug for Events {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let inner = self.inner.borrow();
        let total: usize = inner.named.values().map(|by_id| by_id.len()).sum();
        f.debug_struct("Events")
            .field("names", &inner.named.len())
            .field("subscribers", &total)
            .field("any_subscribers", &inner.any.len())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn name_and_context_round_trip() {
        let event = Event::new("explorer.open").with(String::from("/a/b.md"));
        assert_eq!(event.name(), "explorer.open");
        assert_eq!(event.context::<String>().map(String::as_str), Some("/a/b.md"));
        assert!(event.context::<u32>().is_none());
    }

    #[test]
    fn no_context_is_fine() {
        let event = Event::new("app.ready");
        assert!(!event.has_context());
        assert!(event.context::<u8>().is_none());
    }

    #[test]
    fn subscribe_marks_interest() {
        let events = Events::new();
        let _sub = events.on("a.b", |_, _| {});
        assert!(events.has_subscribers("a.b"));
        assert_eq!(events.subscriber_count("c.d"), 0);
    }

    #[test]
    fn subscription_drop_unregisters() {
        let events = Events::new();
        let sub = events.on("a.b", |_, _| {});
        assert_eq!(events.subscriber_count("a.b"), 1);
        drop(sub);
        assert_eq!(events.subscriber_count("a.b"), 0);
    }

    #[test]
    fn cancel_unregisters() {
        let events = Events::new();
        let sub = events.on("x.y", |_, _| {});
        sub.cancel();
        assert_eq!(events.subscriber_count("x.y"), 0);
    }

    #[test]
    fn names_do_not_interfere() {
        let events = Events::new();
        let _a = events.on("one", |_, _| {});
        let _b = events.on("two", |_, _| {});
        assert_eq!(events.subscriber_count("one"), 1);
        assert_eq!(events.subscriber_count("two"), 1);
    }

    #[test]
    fn any_watcher_counts_as_interest_and_unregisters() {
        let events = Events::new();
        let sub = events.on(ANY, |_, _| {});
        assert!(events.has_subscribers("anything.at.all"));
        drop(sub);
        assert!(!events.has_subscribers("anything.at.all"));
    }
}
