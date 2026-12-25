use gpui_kit::{AnyView, App, Window};
use std::fmt;
use std::rc::Rc;

/// 视图工厂：在真正渲染时才创建实体。
///
/// 之所以不是直接持有 `AnyView`：条目可以先声明、后入树，
/// 也让同一个条目在被重新显示时不复用旧实体（Detail 走池时例外，见 `detail`）。
#[derive(Clone)]
pub struct View(Rc<dyn Fn(&mut Window, &mut App) -> AnyView + 'static>);

impl View {
    pub fn new(f: impl Fn(&mut Window, &mut App) -> AnyView + 'static) -> Self {
        View(Rc::new(f))
    }

    /// 每次调用都产出新的视图实例。
    pub fn build(&self, window: &mut Window, cx: &mut App) -> AnyView {
        (self.0)(window, cx)
    }
}

impl fmt::Debug for View {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("View(..)")
    }
}

impl<T: Fn(&mut Window, &mut App) -> AnyView + 'static> From<T> for View {
    fn from(f: T) -> Self {
        View::new(f)
    }
}
