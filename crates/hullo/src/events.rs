//! 事件总线。
//!
//! 插件之间不互相持有句柄：发布方只管把"发生了什么"投进总线，关心这件事的插件
//! 自己订阅。投递按事件类型分派，订阅方只收到自己声明过的类型。
//!
//! 与 [`crate::mediator`] 的分工：中介者是**取用**——我要一个能力，拿它来调；
//! 总线是**通知**——这件事发生了，谁在意谁处理。前者是同步请求-应答，后者是一对多广播，
//! 发布方不知道也不该知道谁在听。
//!
//! 事件体可以是任意 `'static` 类型。分派在发布方线程同步完成：处理函数拿 `&mut App`，
//! 因此可以在里面 `entity.update(cx, ..)` 触发重绘，也可以在处理过程中再发事件
//! （发布时会先拷贝一份订阅者名单，递归发布不会撞借用）。

use gpui_kit::App as GpuiApp;
use std::any::{Any, TypeId};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::{Rc, Weak};

/// 事件契约的标记 trait。任何 `'static` 类型都自动是事件。
///
/// 不给事件加 `Send + Sync`：事件在界面线程上发布与处理，跨线程来源由发布方自己挪回主线程。
pub trait Event: 'static {}
impl<T: 'static> Event for T {}

type Handler = Rc<dyn Fn(&dyn Any, &mut GpuiApp)>;

#[derive(Default)]
struct Inner {
    next: u64,
    /// 按事件类型分派；每个订阅各占一个自增号，注销按号摘除。
    subs: HashMap<TypeId, HashMap<u64, Handler>>,
}

/// 订阅凭据。丢掉即退订——插件被卸载时不需要额外记账。
///
/// 总线已经销毁时退订是无操作：句柄本身不延长总线寿命（持的是 `Weak`）。
pub struct Subscription {
    inner: Weak<RefCell<Inner>>,
    type_id: TypeId,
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
        if let Some(by_id) = inner.subs.get_mut(&self.type_id) {
            by_id.remove(&self.id);
            if by_id.is_empty() {
                inner.subs.remove(&self.type_id);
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

    /// 订阅某类事件。返回的凭据丢掉即退订。
    pub fn subscribe<E: Event>(&self, handler: impl Fn(&E, &mut GpuiApp) + 'static) -> Subscription {
        let mut inner = self.inner.borrow_mut();
        let id = inner.next;
        inner.next += 1;
        let handler: Handler = Rc::new(move |event: &dyn Any, cx: &mut GpuiApp| {
            // 类型键由订阅时写死，取不回来说明分派表被写坏了；这种情况静默跳过，
            // 让界面继续跑，比在渲染栈上 panic 更合适。
            if let Some(typed) = event.downcast_ref::<E>() {
                handler(typed, cx);
            }
        });
        inner
            .subs
            .entry(TypeId::of::<E>())
            .or_default()
            .insert(id, handler);
        Subscription {
            inner: Rc::downgrade(&self.inner),
            type_id: TypeId::of::<E>(),
            id,
        }
    }

    /// 发布事件，同步分派给当前所有订阅者。返回处理函数的个数。
    ///
    /// 先拷名单再逐个调用：处理函数里再发布、再订阅都不会撞上借用冲突。
    pub fn emit<E: Event>(&self, event: &E, cx: &mut GpuiApp) -> usize {
        let handlers: Vec<Handler> = {
            let inner = self.inner.borrow();
            inner
                .subs
                .get(&TypeId::of::<E>())
                .map(|by_id| by_id.values().cloned().collect())
                .unwrap_or_default()
        };
        for handler in &handlers {
            handler(event as &dyn Any, cx);
        }
        handlers.len()
    }

    /// 某类事件当前的订阅数，供诊断与启动自检。
    pub fn subscriber_count<E: Event>(&self) -> usize {
        let inner = self.inner.borrow();
        inner
            .subs
            .get(&TypeId::of::<E>())
            .map(|by_id| by_id.len())
            .unwrap_or(0)
    }

    /// 有没有人关心这类事件。发布方可以据此决定要不要准备事件体。
    pub fn has_subscribers<E: Event>(&self) -> bool {
        self.subscriber_count::<E>() > 0
    }
}

impl std::fmt::Debug for Events {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let inner = self.inner.borrow();
        let total: usize = inner.subs.values().map(|by_id| by_id.len()).sum();
        f.debug_struct("Events")
            .field("types", &inner.subs.len())
            .field("subscribers", &total)
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[derive(Debug, PartialEq)]
    struct Opened(u32);

    #[derive(Debug, PartialEq)]
    struct Closed;

    #[test]
    fn subscribe_marks_interest() {
        let events = Events::new();
        let _sub = events.subscribe::<Opened, _>(|_, _| {});
        assert!(events.has_subscribers::<Opened>());
        assert!(!events.has_subscribers::<Closed>());
    }

    #[test]
    fn subscription_drop_unregisters() {
        let events = Events::new();
        let sub = events.subscribe::<Opened, _>(|_, _| {});
        assert_eq!(events.subscriber_count::<Opened>(), 1);
        drop(sub);
        assert_eq!(events.subscriber_count::<Opened>(), 0);
    }

    #[test]
    fn cancel_unregisters() {
        let events = Events::new();
        let sub = events.subscribe::<Closed, _>(|_, _| {});
        sub.cancel();
        assert_eq!(events.subscriber_count::<Closed>(), 0);
    }

    #[test]
    fn types_do_not_interfere() {
        let events = Events::new();
        let _a = events.subscribe::<Opened, _>(|_, _| {});
        let _b = events.subscribe::<Closed, _>(|_, _| {});
        assert_eq!(events.subscriber_count::<Opened>(), 1);
        assert_eq!(events.subscriber_count::<Closed>(), 1);
    }

}
