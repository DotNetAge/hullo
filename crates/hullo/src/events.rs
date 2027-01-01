//! 事件总线。
//!
//! 插件之间不互相持有句柄：发布方只管把"发生了什么"投进总线，关心这件事的插件
//! 自己按名字订阅。**事件只有一种形态**——`Event { name, args }`，不按类型分派，
//! 也不要求为每个事件定义一个类型：名字由发布方自己定，参数是「参数名 → 值」的列表，
//! 和 Redis 投递消息一样，值可以是任意 `'static` 类型，只当字符串用也够。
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

/// 一件发生过的事：名字 + 具名参数。
///
/// 名字由发布方自己起，只描述"发生了什么"，不写接收方；框架不规定格式，也不往里塞
/// 任何别人的名字。参数是「参数名 → 值」的列表，和 Redis 投递消息一样：发布方给什么，
/// 接收方就按参数名取什么。值可以是任意 `'static` 类型，接收方按类型取回；
/// 只当字符串用也完全够——参数名本身就是字符串。
pub struct Event {
    name: Cow<'static, str>,
    args: Vec<(Cow<'static, str>, Rc<dyn Any>)>,
}

impl Event {
    /// 只有名字、不带参数的事件。
    pub fn new(name: impl Into<Cow<'static, str>>) -> Self {
        Self {
            name: name.into(),
            args: Vec::new(),
        }
    }

    /// 加一个具名参数。接收方用 [`Event::arg`] 按参数名 + 类型取。
    ///
    /// 多个接收方共享同一份值（`Rc`），所以放进来的值不必实现 `Clone`。
    /// 同名参数后加的覆盖先加的。
    pub fn with<T: 'static>(mut self, name: impl Into<Cow<'static, str>>, value: T) -> Self {
        self.set_arg(name, Rc::new(value));
        self
    }

    /// 值已经是 `Rc<dyn Any>` 时用它，省一层包装。
    pub fn with_shared(mut self, name: impl Into<Cow<'static, str>>, value: Rc<dyn Any>) -> Self {
        self.set_arg(name, value);
        self
    }

    fn set_arg(&mut self, name: impl Into<Cow<'static, str>>, value: Rc<dyn Any>) {
        let name = name.into();
        self.args.retain(|(existing, _)| existing != &name);
        self.args.push((name, value));
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    /// 有没有带参数。
    pub fn has_args(&self) -> bool {
        !self.args.is_empty()
    }

    /// 带了哪些参数名，按加入顺序。
    pub fn arg_names(&self) -> impl Iterator<Item = &str> {
        self.args.iter().map(|(name, _)| name.as_ref())
    }

    pub fn has_arg(&self, name: &str) -> bool {
        self.args.iter().any(|(existing, _)| existing == name)
    }

    /// 按参数名借出值；名字不对或类型不对都返回 `None`。
    pub fn arg<T: 'static>(&self, name: &str) -> Option<&T> {
        self.args
            .iter()
            .find(|(existing, _)| existing == name)
            .and_then(|(_, value)| value.downcast_ref::<T>())
    }

    /// 拿一份值（`Rc` 加一次引用），适合要存下来慢慢用的接收方。
    pub fn arg_rc<T: 'static>(&self, name: &str) -> Option<Rc<T>> {
        self.args
            .iter()
            .find(|(existing, _)| existing == name)
            .and_then(|(_, value)| value.clone().downcast::<T>().ok())
    }

    /// 按字符串取参数的简写：值本来就是 `String` 时最常用。
    pub fn str(&self, name: &str) -> Option<&str> {
        self.arg::<String>(name).map(String::as_str)
    }
}

impl std::fmt::Debug for Event {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Event")
            .field("name", &self.name)
            .field("args", &self.arg_names().collect::<Vec<_>>())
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

    /// 有没有人关心这个名字的事件（通配订阅者也算）。发布方可以据此决定要不要准备参数。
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
    fn name_and_named_args_round_trip() {
        let event = Event::new("file_opened")
            .with("path", String::from("/a/b.md"))
            .with("line", 42usize);
        assert_eq!(event.name(), "file_opened");
        assert_eq!(event.str("path"), Some("/a/b.md"));
        assert_eq!(event.arg::<usize>("line"), Some(&42));
        assert_eq!(event.arg::<u32>("line"), None); // 类型不对
        assert_eq!(event.str("missing"), None); // 名字不对
        assert!(event.has_arg("path"));
        assert_eq!(event.arg_names().collect::<Vec<_>>(), vec!["path", "line"]);
    }

    #[test]
    fn same_name_overwrites() {
        let event = Event::new("x")
            .with("k", String::from("a"))
            .with("k", String::from("b"));
        assert_eq!(event.str("k"), Some("b"));
        assert_eq!(event.arg_names().count(), 1);
    }

    #[test]
    fn no_args_is_fine() {
        let event = Event::new("app_ready");
        assert!(!event.has_args());
        assert_eq!(event.str("anything"), None);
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
