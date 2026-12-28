---
name: hullo-overlays-and-prefs
description: 用 hullo 的四个覆盖面与设置：工具轨之外的模态与横幅、栈式抽屉、可拖动浮窗、设置页与行。当要「弹一个模态、弹横幅提示、压一层抽屉做编辑表单、开一个可拖动浮窗、加设置页或设置开关」时使用；提到 hullo Overlay / Sheet / Floater / Settings 时主动使用。
metadata:
  name_zh: hullo 浮层与设置
  version: 1.0.0
  author: Ray
---

# hullo 浮层与设置

## 何时使用

- 要弹模态、横幅、抽屉、浮窗，或加设置页/设置行
- 判断该用 Sheet 还是 Modal、该用 Floater 还是 Detail
- 抽屉关不掉、关掉一层上面的层也没了、浮窗拖出屏幕抓不回来

## 先选形状

| 用户要做的事 | 用 |
|---|---|
| 进入另一个完整工作面（写长文、编辑单据） | Sheet（栈式，自底向上铺满整窗） |
| 打断并等一个决定（确认、输入一个值） | Modal（唯一，Esc 关闭） |
| 通知，不打断 | Banner（可堆叠，无遮罩，不抢焦点） |
| 临时参照窗口（监控、预览，多开不阻塞） | Floater |
| 常驻并排看细节（跟随主工作面） | Detail，不是浮层 |

## 模态与横幅

```rust
app.overlay().modal(OverlayEntry { id: Id::from("confirm"), kind: OverlayKind::Modal, view });
app.overlay().banner(OverlayEntry { id: Id::from("offline"), kind: OverlayKind::Banner, view });
app.overlay().dismiss("confirm");   // 装配期撤回；运行期由壳的关闭路径处理
```

- `OverlayEntry` 没有构造器，按结构体字面量写：`{ id, kind, view }`。
- 模态互斥只靠 `OverlayRegistry::modal` 里的 `debug_assert`，release 下第二个模态不会被拦，启动期校验也不查。装第二个模态要在装配期自查。
- `active_modal()` 取最后一个模态；横幅按注册顺序纵向堆叠。
- 模态要自己做 Esc 关闭与焦点归还：打开时把焦点移进卡片第一个可聚焦元素，关闭时还给打开前的持有者。
- popover 不在这里：贴着某元素的小浮层由插件在自己视图内画，壳不提供「贴在任意位置」的容器。

## 抽屉（Sheet）

```rust
let entry = SheetEntry::new("compose", "新建邮件", View::new(|_, cx| cx.new(|_| ComposeSheet).into()))
    .trail(View::new(|_, cx| cx.new(|_| ComposeTrail).into()));  // 底部工具条，可选

app.sheet().push(entry);                          // 装配期开场就压一层
host.open_sheet(entry, cx)?;                       // 运行期压栈（fresh 语义）
host.close_sheet(Id::from("compose"), cx)?;        // 关掉该层及其上面的层
```

- 栈式：新层压在旧层上，逐层退出；下层不从树里摘掉但不可交互，滚动位置保留。
- 不消费 `order`：层叠顺序只认注册先后。
- `push` / `open_sheet` 是 **fresh 语义**：同 id 已在栈中时旧层出栈、视图缓存清掉、重建新实例。每次打开都是全新视图，打开方负责回填真值。
- `pop_id` 关闭会截断该层及其上的所有层；`pop()` 只出栈顶。
- 头部是壳固有 chrome：居中标题 + 尾部关闭钮，高 52。插件只给标题、内容面与可选 trail。
- 出入场：滑入/滑出 200ms（`ui::SHEET_ANIM` + `ease_out_quad`），遮罩 `SHEET_SCRIM_ALPHA 0.25` 淡入淡出；只动位移不做透明度渐变——全屏面板半透明会露出下层，看起来像两套内容叠着。关闭要等动画收尾才真正出栈，期间重复关闭意图幂等。
- Esc 连关多层逐层排队：正在滑出的层不再受理，从栈顶向下找第一个静止的层。

## 浮窗（Floater）

```rust
app.floater().add(
    FloaterEntry::new("monitor", "监控", 360., 240., View::new(|_, cx| cx.new(|_| Monitor).into()))
        .animation(FloaterAnimation::Fade),   // Zoom（缺省）/ Fade / None
);
app.floater().close("monitor");
```

- 头部是模拟交通灯，只有一个红灯 = 关闭；不给最大/最小化，它是临时参照窗口不是二级窗口。
- 必须多开：多个浮窗靠点击置顶排序，无遮罩、不抢 Esc。
- 位置与尺寸按「会话内有效、重启归位」处理；拖动时头部 clamp 在窗口内，允许拖出一半、不允许整个头出去导致抓不回来。
- 高频重建的面板用 `FloaterAnimation::None`，动画会拖慢视觉刷新。

## 设置（Settings）

```rust
app.settings()
    .page(PrefPage::new("appearance", "外观").icon(IconName::Palette).order(10))
    .row(PrefRow::new("theme-toggle", View::new(|_, cx| cx.new(|_| ThemeRow).into()))
        .on_page("appearance"));

app.settings().row(PrefRow::new("misc", view));   // 不给 page 就落内置「通用」页
```

- 内置「通用」页恒存在、不可移除（`SettingsRegistry::GENERAL`），未指定 `page` 的行都落这里。
- `PrefRow` 是「行即视图」：整行交给插件自绘。壳不给行内三段式排版，行高与点击目标由视图自己保证（≥44）。
- 页可整页自定义（`PrefPage::view`），也可只放行。
- 移除当前活动页回退到「通用」；`remove_page("general")` 恒返回 `false`。
- 开合与当前页由壳持有，经 `ShellHost` 或快捷键触发，插件不写这两个状态。

## 纪律边界

- 自绘弹层/设置行前先过 `hullo-shell-integration` 的「自绘前先查 gpui-kit」表：`dialog` / `popover` / `notification` / `switch` / `select` / `setting` 都有现成组件。
- 禁止把 Sheet 与 Modal 合并成一个组件再打一堆开关：遮罩、居中、能否叠是两种语义。
- 禁止用透明度渐变做全屏面板的出入场。
- 禁止在 Floater 上加速度弹窗式的「确定/取消」：它不阻塞，语义是参照。
- 禁止装配期之外的代码直接 `app.overlay()` / `app.sheet()` 改注册表：运行期走 `ShellHost`。

## 失败模式

- 现象：第二个模态静默覆盖第一个，Esc 不知道关谁。原因：互斥只有 `debug_assert`。动作：装配期自查，保证至多一个模态；运行期要换模态先关旧的。
- 现象：`close_sheet` 之后连下面那层也没了。原因：用了 `pop_id` 而不是逐层出栈——它截断该层及其上所有层。动作：逐层关，或明确这是「回到某层」的语义。
- 现象：同一个 id 的抽屉关了再开，里面输入的内容丢了。原因：fresh 语义本来就会重建。动作：数据先落到插件服务，打开时回填。
- 现象：浮窗标题拖出窗口后再也点不到。原因：拖动没做 clamp。动作：拖动时保证头部仍在窗口内。
- 现象：设置行出现在「通用」页。原因：`on_page` 写了一个不存在的页 id。动作：先 `page()`，再 `row().on_page()`，否则启动期报 `DanglingRef { from: "settings" }`。
