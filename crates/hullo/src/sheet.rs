//! Sheet 层渲染与抽屉动画。
//!
//! 快达移动端抽屉风格：打开时整层由下向上滑入、背景遮罩淡入；关闭时由上向下
//! 滑出、遮罩淡出，到点后才真正出栈（出栈由壳在渲染帧驱动，见 `Shell::finish_closing_sheets`）。

use crate::shell::Shell;
use crate::surfaces::chrome::SheetEntry;
use crate::ui;
use gpui_kit::assets::IconName;
use gpui_kit::component::{
    ActiveTheme as _,
    button::{Button, ButtonVariants as _},
    h_flex, v_flex,
};
use gpui_kit::*;

/// 一层 Sheet 的动画相位：打开代次驱动滑入，关闭代次驱动滑出。
///
/// 动画元素 id 带代次：fresh 重开（同 id 出栈重压）必然换新代次，动画必然重放；
/// 常态复用的层代次不变，动画状态跨帧稳定，不会反复触发。
#[derive(Clone, Copy)]
pub(crate) struct SheetAnim {
    pub open_epoch: u64,
    /// 关闭代次：有值表示该层正在滑出。
    pub closing: Option<u64>,
}

/// ease-out 二次曲线：起步快、收尾缓，抽屉滑动的标准手感。
fn ease_out_quad(delta: f32) -> f32 {
    1.0 - (1.0 - delta) * (1.0 - delta)
}

/// 一层 Sheet：背景遮罩 + 标题条 + 内容区 + 可选底栏。整层 occlude：模态层，穿透一律阻断。
///
/// `window_height` 是滑入/滑出的位移行程（层高即整窗高，y 偏移从层高到 0）。
pub(crate) fn sheet_layer(
    entry: &SheetEntry,
    view: AnyView,
    trail: Option<AnyView>,
    window_height: f32,
    anim: SheetAnim,
    cx: &mut Context<Shell>,
) -> AnyElement {
    let bg = cx.theme().background;
    let fg = cx.theme().foreground;
    let border = cx.theme().border;
    let id_for_close = entry.id.clone();

    // 背景遮罩：随动画淡入/淡出；从第一帧起就 occlude（模态不漏点击）。
    let scrim_epoch = anim.closing.unwrap_or(anim.open_epoch);
    let scrim_closing = anim.closing.is_some();
    let mut scrim = div()
        .occlude()
        .bg(hsla(0., 0., 0., ui::SHEET_SCRIM_ALPHA));
    {
        let style = scrim.style();
        style.position = Some(Position::Absolute);
        style.inset.top = Some(px(0.).into());
        style.inset.left = Some(px(0.).into());
        style.inset.right = Some(px(0.).into());
        style.inset.bottom = Some(px(0.).into());
    }
    let scrim = scrim.with_animation(
        format!("sheet-scrim-{}-{}", entry.id.as_str(), scrim_epoch),
        Animation::new(ui::SHEET_ANIM).with_easing(ease_out_quad),
        move |el, delta| el.opacity(if scrim_closing { 1.0 - delta } else { delta }),
    );

    let header = h_flex()
        .h(px(ui::SHEET_HEADER_HEIGHT))
        .flex_shrink_0()
        .px(px(ui::SIDEBAR_PAD_X))
        .items_center()
        .border_b(px(ui::DIVIDER))
        .border_color(border)
        .child(div().flex_1())
        .child(
            div()
                .text_sm()
                .font_weight(gpui_kit::FontWeight::MEDIUM)
                .text_color(fg)
                .child(entry.title.clone()),
        )
        .child(
            div()
                .flex_1()
                .flex()
                .justify_end()
                .child(
                    Button::new(format!("hullo-sheet-close-{}", entry.id.as_str()))
                        .ghost()
                        .icon(IconName::Close)
                        .on_click(cx.listener(move |this: &mut Shell, _, _, cx| {
                            this.intent_close_sheet(id_for_close.clone(), cx);
                        })),
                ),
        );

    let mut layer = v_flex()
        .size_full()
        .bg(bg)
        .child(header)
        .child(div().flex_1().min_h_0().child(view));
    if let Some(trail) = trail {
        layer = layer.child(
            div()
                .flex_shrink_0()
                .px(px(ui::SIDEBAR_PAD_X))
                .py(px(ui::RAIL_ZONE_HEIGHT / 4.))
                .border_t(px(ui::DIVIDER))
                .border_color(border)
                .child(trail),
        );
    }
    // 整层 occlude（含顶层）：Sheet 是模态层，覆盖区的点击一律不得穿透触发
    // 下层 Dock 内容（实证：顶层不 occlude 时点 Sheet 内按钮会同时点中底层同位卡片）。
    layer = layer.occlude();
    // 铺满整窗：绝对定位 + 四边贴边，压在 Dock 之上；滑入/滑出时上下 inset 反向
    // 偏移同一行程，层高保持不变，整层垂直平移（超出窗口的部分由窗口裁掉）。
    {
        let style = layer.style();
        style.position = Some(Position::Absolute);
        style.inset.top = Some(px(0.).into());
        style.inset.left = Some(px(0.).into());
        style.inset.right = Some(px(0.).into());
        style.inset.bottom = Some(px(0.).into());
    }
    // 由下向上滑入：y 偏移从层高到 0；由上向下滑出：从 0 到层高。遮罩与层同曲率同相位。
    let (anim_id, sliding_out) = match anim.closing {
        Some(epoch) => (format!("sheet-out-{}-{}", entry.id.as_str(), epoch), true),
        None => (
            format!("sheet-in-{}-{}", entry.id.as_str(), anim.open_epoch),
            false,
        ),
    };
    let panel = layer
        .with_animation(
            anim_id,
            Animation::new(ui::SHEET_ANIM).with_easing(ease_out_quad),
            move |el, delta| {
                let offset = window_height * if sliding_out { delta } else { 1.0 - delta };
                el.top(px(offset)).bottom(px(-offset))
            },
        )
        .into_any_element();

    // 层根：整窗大小的容器，遮罩在下、层体在上，一次进栈一层。
    let mut layer_root = div();
    {
        let style = layer_root.style();
        style.position = Some(Position::Absolute);
        style.inset.top = Some(px(0.).into());
        style.inset.left = Some(px(0.).into());
        style.inset.right = Some(px(0.).into());
        style.inset.bottom = Some(px(0.).into());
    }
    layer_root.child(scrim).child(panel).into_any_element()
}