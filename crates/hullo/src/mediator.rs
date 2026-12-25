use crate::error::ServiceError;
use crate::host::ShellHost;
use std::any::{Any, TypeId};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

/// 服务契约的标记 trait。
///
/// 任何 `'static` 类型都自动成为可注册的服务类型。这里不要求 `Send + Sync`：
/// 界面服务持有实体句柄，本就只活在主线程上；跨线程的服务实现由实现方自己加锁。
pub trait Service: 'static {}
impl<T: 'static> Service for T {}

type Slot = Rc<dyn Any>;

/// 中介者：按类型登记并转发能力。
///
/// 只做三件事——存、取、注销。不做业务转换、不托管生命周期、不承载 UI。
///
/// 壳自身的意图服务单独占一个槽：它是 `dyn ShellHost` 这样的 trait 对象，
/// 类型擦除后无法安全地取回，所以不做成“按类型查表”的一项。
#[derive(Default)]
pub struct ServiceContext {
    table: RefCell<HashMap<TypeId, (Slot, &'static str)>>,
    shell_host: RefCell<Option<Rc<dyn ShellHost>>>,
}

impl ServiceContext {
    pub fn new() -> Self {
        Self::default()
    }

    /// 提供方注册。同一类型重复提供是编程错误，立即失败。
    pub fn provide<T: Service>(&self, impl_: Rc<T>) -> Result<(), ServiceError> {
        let key = TypeId::of::<T>();
        let name = std::any::type_name::<T>();
        let mut table = self.table.borrow_mut();
        if table.contains_key(&key) {
            return Err(ServiceError::AlreadyProvided(name));
        }
        table.insert(key, (impl_ as Slot, name));
        Ok(())
    }

    /// 消费方取用。缺失即错误，不 panic、不给空实现。
    pub fn require<T: Service>(&self) -> Result<Rc<T>, ServiceError> {
        let table = self.table.borrow();
        let (slot, _) = table
            .get(&TypeId::of::<T>())
            .ok_or(ServiceError::Missing(std::any::type_name::<T>()))?;
        let typed = slot
            .clone()
            .downcast::<T>()
            .expect("类型键与实例类型不一致，说明 provide 内部有缺陷");
        Ok(typed)
    }

    /// 可选依赖。拿不到返回 `None`，属合法用法。
    pub fn optional<T: Service>(&self) -> Option<Rc<T>> {
        self.require::<T>().ok()
    }

    /// 注销。既有句柄仍可用，但新取用失败——这正是“已注销但未失效”的语义。
    pub fn revoke<T: Service>(&self) -> bool {
        let mut table = self.table.borrow_mut();
        table.remove(&TypeId::of::<T>()).is_some()
    }

    /// 壳发布自己的意图服务。壳在创建时调用一次。
    pub fn provide_shell_host(&self, host: Rc<dyn ShellHost>) -> Result<(), ServiceError> {
        let mut slot = self.shell_host.borrow_mut();
        if slot.is_some() {
            return Err(ServiceError::AlreadyProvided("dyn ShellHost"));
        }
        *slot = Some(host);
        Ok(())
    }

    /// 取壳的意图服务。插件在 `mount` 里拿它。
    pub fn shell_host(&self) -> Option<Rc<dyn ShellHost>> {
        self.shell_host.borrow().clone()
    }

    /// 当前已登记的服务类型名，供诊断与启动期报错使用。
    pub fn provided(&self) -> Vec<&'static str> {
        let table = self.table.borrow();
        let mut names: Vec<&'static str> = table.values().map(|(_, name)| *name).collect();
        if self.shell_host.borrow().is_some() {
            names.push("dyn ShellHost");
        }
        names
    }
}

impl std::fmt::Debug for ServiceContext {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ServiceContext")
            .field("provided", &self.provided())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // 服务表的 key 是具体类型：trait 对象无法在不安全的前提下取回，
    // 因此契约由具体类型承载，trait 只用于给实现方约束接口。
    #[derive(Debug, PartialEq)]
    struct Clock(u64);

    #[derive(Debug, PartialEq)]
    struct Store(&'static str);

    #[test]
    fn provide_then_require() {
        let ctx = ServiceContext::new();
        ctx.provide(Rc::new(Clock(42))).unwrap();
        assert_eq!(*ctx.require::<Clock>().unwrap(), Clock(42));
    }

    #[test]
    fn duplicate_provide_is_error() {
        let ctx = ServiceContext::new();
        ctx.provide(Rc::new(Clock(1))).unwrap();
        let err = ctx.provide(Rc::new(Clock(2))).unwrap_err();
        assert!(matches!(err, ServiceError::AlreadyProvided(_)));
    }

    #[test]
    fn missing_require_is_error() {
        let ctx = ServiceContext::new();
        assert!(matches!(
            ctx.require::<Clock>().unwrap_err(),
            ServiceError::Missing(_)
        ));
        assert!(ctx.optional::<Clock>().is_none());
    }

    #[test]
    fn types_do_not_collide() {
        let ctx = ServiceContext::new();
        ctx.provide(Rc::new(Clock(7))).unwrap();
        ctx.provide(Rc::new(Store("cache"))).unwrap();
        assert_eq!(*ctx.require::<Clock>().unwrap(), Clock(7));
        assert_eq!(*ctx.require::<Store>().unwrap(), Store("cache"));
    }

    #[test]
    fn revoke_keeps_existing_handle_alive() {
        let ctx = ServiceContext::new();
        ctx.provide(Rc::new(Clock(7))).unwrap();
        let held = ctx.require::<Clock>().unwrap();
        assert!(ctx.revoke::<Clock>());
        assert!(ctx.require::<Clock>().is_err());
        assert_eq!(*held, Clock(7));
    }
}
