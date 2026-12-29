---
name: hullo-sidebar
description: 用 hullo 的侧栏：声明式分节行、节头折叠、rail 收起态，或用组件库 Sidebar 自建整栏内容。当要「加侧栏行、加分组、徽标、把某个分组做成可折叠、侧栏收起只留图标、宿主自己用 Sidebar 组件画侧栏」时使用；提到 hullo 侧栏、SidebarPlan、sidebar_kit、rail 宽时主动使用。
metadata:
  name_zh: hullo 侧栏
  version: 1.0.0
  author: Ray
---

# hullo 侧栏

## 何时使用

- 往侧栏加一节、一行，或加徽标、行尾文字、图标
- 要让整栏交给组件库的 `Sidebar`（键盘导航、无障碍角色、嵌套子菜单、组标题后缀）
- 侧栏收起成 rail 时行没图标/宽度不对/折叠后文字还在
- 报告「分组不能折叠」「行之间太挤」「行没有悬停反馈」

## 两条路径，先选一条

| 需要 | 路径 |
|---|---|
| 常规分节导航，行由壳画 | 声明式：`Section` + `Row`（默认） |
| 键盘导航、`Role::TreeItem` 无障碍、嵌套子菜单、组标题带按钮、行带动作回调 | 整栏自定义：`app.sidebar().content(...)` + `hullo::sidebar_kit::Sidebar` |

规则是**整栏优先**：设了 `content`，标题块以下的节、行、头尾席位全部不参与渲染，壳只提供区域（底色、玻璃、右分隔线、顶行、标题块）。去掉 `content` 立刻回到声明式。两者共用同一个外壳，不是两套视图。

## 声明式路径

```rust
app.sidebar().title("app").subtitle("0.1 · 邮件示例");

app.sidebar()
    .section(Section::new("work").title("工作区").order(10))
    .row(Row::nav("inbox", "收件箱").icon(IconName::Inbox).badge(Badge::Count(12)))
    .row(Row::nav("sent", "已发送").icon(IconName::Send).trailing("昨天"));

app.sidebar()
    .section(Section::new("tools").title("工具").order(20))
    .row(Row::action("compose", "写邮件").icon(IconName::PenLine));

app.sidebar().header(view);  // 顶行固定席位，不随滚动
app.sidebar().footer(view);  // 底部固定席位，不随滚动
```

### 脚底随折叠变形用 `footer_with`

`footer(view)` 交出的是一个固定实体，它看不见侧栏此刻是展开还是 rail。脚底入口若要在 rail 档只剩图标（设置、账户这类入口的常态需求），改用工厂：

```rust
app.sidebar().footer_with(|region, window, cx| {
    // region.compact 为真即 rail 档；region.selected 是当前选中行
    cx.new(|_| MyFooter { compact: region.compact }).into()
});
```

工厂每帧按当前壳态重建，与整栏 `content` 同一套形状；两者同时声明时 `footer_with` 优先。rail 档里壳已给脚底加了 `SIDEBAR_PAD_X`，行内自己 `justify_center()` 即可与上面图标列对齐。

- `section()` 返回 `&mut Section`，`row()` / `custom()` 返回 `&mut Self`，链式写不出错；`title()` / `subtitle()` / `header()` / `footer()` 在注册表上一层。
- `Section`：`id` 唯一、`title`（不给就不画节头）、`icon`（rail 态的节替身）、`order` 升序（同值保持声明顺序）、`body`。
- `Row`：`id`、`label`、`icon`（rail 态唯一可见内容）、`badge`（`Badge::Count(n)` / `Badge::Dot`，存在时压过 `trailing`）、`trailing`、`kind`（`Nav` / `Action`）、`on_click`。
- 动态增删：`remove_row(section_id, row_id) -> bool`，节不存在返回 `false`。没有公开的 `append`：运行期往已注册的节加行需要先改注册表重建，宿主不要假设热插拔。

### 行 id 契约与联动

`Nav` 行 id 与 content 条目 id 同名时，点行自动「选中 + 激活同名内容 +（若存在同名 detail）打开详情」。这就是为什么一个侧栏行通常不需要再写回调。

### `Action` 行当前是死路

`RowKind::Action` 的行可以点，但壳拿到点击后直接 `return`，`Row::on_click` 这个字段全仓没有任何调用点。要真正的动作行，走整栏自定义路径，用组件 `SidebarMenuItem::on_click`。

## 整栏自定义路径

```rust
app.sidebar().content(|region, _window, _cx| {
    use hullo::sidebar_kit::{Sidebar, SidebarGroup, SidebarMenu, SidebarMenuItem};

    let groups = SidebarGroup::new("工作区")
        .suffix(|_, _| button_or_badge_into_element())
        .child(
            SidebarMenu::new()
                .child(SidebarMenuItem::new("收件箱").id("inbox").icon(IconName::Inbox)
                    .active(region.selected.as_ref().is_some_and(|id| id.as_str() == "inbox")))
                .child(SidebarMenuItem::new("已发送").id("sent").icon(IconName::Send)
                    .suffix(|_, _| badge_into_element())),
        );

    Sidebar::new("host-sidebar")
        .collapsed_width(hullo::ui::RAIL_WIDTH)   // 母版栏位 100，组件默认 48
        .w(px(hullo::ui::SIDEBAR_WIDTH))
        .collapsed(region.compact)
        .child(groups)
        .into_any_element()
});
```

- `region` 只给两个事实：`compact`（是否收起）、`selected`（当前选中行 id）。传给壳的渲染函数的 `window` / `cx` 可以用来建子实体。
- **必须设 `collapsed_width(ui::RAIL_WIDTH)`**：组件把收起宽写死 48 并覆盖调用方宽度。本仓用 `[patch.crates-io]` 把 `gpui-component` 指向 `vendor/gpui-component`，只多了这一个入口；换回上游版本前先确认上游已支持可配收起宽，否则 rail 退回 48。
- 行点击要生效，必须自己接：`SidebarMenuItem::on_click(|_event, _window, cx| ...)`，在闭包里用 `HostSlot` 取壳再发意图：

```rust
let slot = slot.clone();
SidebarMenuItem::new("已发送").id("sent").on_click(move |_, _, cx| {
    if let Some(host) = slot.borrow().clone() {
        host.activate_content(hullo::Id::from("sent"), cx).ok();
    }
});
```

- 组标题的 `suffix` 是 `Fn(&mut Window, &mut App) -> IntoElement`，收起态自动隐藏；行尾的 `suffix` 同理。
- hullo 自己的 `Badge` / `Button` 与组件库同名类型冲突：在示例里用两个助手函数取 `hullo::gpui_kit::component::badge::Badge`、`hullo::gpui_kit::component::button::Button`，尺寸要 `use Sizable`。

## 壳已实现的行为（不要重做）

- 节头可折叠：点节头只切本组行显隐，不导航、不改选中项；`180ms` 高度插值（`ui::SECTION_ANIM` + `ease_out_quad`），行保持挂载不卸载；动画未走完时重复点同一节头不生效。rail 态没有节头，也就不存在分组折叠。
- 行悬停：`list.hover.background`；选中 `list.active.background`；选中行不叠悬停色、不用品牌色填充。
- 行几何：高 36、圆角 8、左右内边距 10、图标 16 + 间距 12、无行间距；分组之间靠节头上下留白 24 / 10 分隔。
- 行左对齐由几何保证（图标定宽、文字占余宽、行尾贴右）；**不要用居中标签的按钮实现行**，否则每行文字落在不同横坐标。
- rail 态：宽度 100，行退化为 36×36 图标盒水平居中，`label` 与 `badge` 不渲染，节头隐藏、节间加细分隔线；折叠开关改为标题格悬停换出。

## 纪律边界

- 自绘任何侧栏控件前先过 `hullo-shell-integration` 的「自绘前先查 gpui-kit」表：`sidebar` / `tree` / `Menu` / `Badge` 都有现成组件，能找到就不许手搓。
- 禁止自己给侧栏加水平内边距或 `w_full` + 左右 `mx`：会横向溢出；根内边距与行内边距由 `ui::SIDEBAR_PAD_X` / `ROW_PAD_X` 各自负责。
- 禁止把 `Section` 的 `title` 当可点动作：节头的职责是折叠，动作放行或组标题 `suffix`。
- 禁止在整栏自定义里再画标题块：`title` / `subtitle` 由壳在 `content` 之上渲染。
- 禁止为了 hover 或折叠去改 `panels.rs` 的几何常量；先确认 `ui.rs` 现有值是否已满足，改常量要同步 `DESIGN-UI.md` 的几何表。

## 失败模式

- 现象：侧栏收起后行里文字还在。原因：没把 `compact` 传给组件（`collapsed(region.compact)` 漏了），或自绘行没按 rail 分支。动作：检查 `region.compact` 是否进入组件构造。
- 现象：收起态宽度 48。原因：没设 `collapsed_width`，或 patch 失效（`Cargo.toml` 的 `[patch.crates-io]` 段被删）。动作：补 `[patch.crates-io] gpui-component = { path = "vendor/gpui-component" }` 并重新 `cargo check`。
- 现象：点整栏自定义的行没反应。原因：`SidebarMenuItem` 没接 `on_click`，只设了 `active`。动作：按上面模板捕获 `HostSlot` 发意图。
- 现象：行的徽标盖住了行尾文字。原因：`badge` 与 `trailing` 同时给。动作：二选一，徽标优先是壳的规则，不是 bug。
- 现象：分组明明有 `icon`，节头看起来比别的组高。原因：带 `icon` 的节头是 36 高、只有 `title` 的节头是小字加 `py(4)`，这是两种密度不是错误。动作：要统一高度就给所有节都配 `icon`。
