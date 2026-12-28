---
name: hullo-content-detail
description: 用 hullo 的内容栏与详情栏：注册内容条目、切活动条目、详情宽度档、显示位与池、头部工具与按钮。当要「加一个主工作面、切内容、打开详情、详情占满或收窄、关闭详情后还能回来、详情宽度不对、标题出现两次」时使用；提到 hullo Content / Detail / WidthMode / 详情池时主动使用。
metadata:
  name_zh: hullo 内容与详情
  version: 1.0.0
  author: Ray
---

# hullo 内容与详情

## 何时使用

- 注册主工作面（Content）或详情（Detail）条目
- 运行期切内容、开/关/占满详情
- 调详情宽度、加详情头部按钮、加栏头工具
- 排查「详情关了再开状态没了」「占满之后内容栏还在」「标题出现两次」

## 内容栏：一个活动条目

```rust
app.content()
    .entry(ContentEntry::new("inbox", View::new(|_, cx| cx.new(|_| InboxView).into()))
        .title("收件箱")
        .order(0))
    .entry(ContentEntry::new("drafts", /* ... */).title("草稿").order(1))
    .activate("inbox");     // 不存在时返回 false 并忽略
```

- 活动条目唯一。启动时若都没 `activate`，`run_with_assets` 会 `fallback_active()` 取 `order` 最小的那个；移除活动条目时回退到 order 最小的存活条目，全空则活动为空。
- 活动条目**保活**：切走只是从树里摘掉，不销毁实体，切回来滚动位置与内部状态仍在。实体缓存键是条目 id。
- 空态：显示位为空时壳画一个居中容器，当前壳内写死了一句「没有可显示的内容」。需要自己的空态就注册一个兜底 content 条目，不要指望壳给文案模板。
- 内容栏不画自己的标题栏：标题在栏头左端呈现（来自 `ContentEntry::title`，`None` 时留空）。视图里再画一次标题就是两个标题。
- 壳不给内容体加内边距（`inner_padding() == false`），`p_4` 之类由视图自己给。

## 详情栏：一个显示位 + 一个池

```rust
app.detail().entry(
    DetailEntry::new("mail-42", "邮件详情", View::new(|_, cx| cx.new(|_| MailDetail).into()))
        .icon(IconName::Mail)
        .owner("inbox")                 // 归属某个 content 条目
        .width(WidthMode::Preferred(360))
        .tool(View::new(|_, cx| cx.new(|_| MarkRead).into())),
);
```

- `title` 必填（详情是「某个东西的细节」，没有无名详情）；`owner` 只是候选绑定，不产生自动联动；`flush` 字段当前无效果（壳本来就不加内边距）；`tool()` 追加的视图排在详情头工具槽里，壳固有「占满」「关闭」两个按钮恒在最右。
- 头部由壳统一渲染（图标 + 标题 + 工具 + 动作，高 48、底部一条分隔线）。宿主不重画。

### 四种宽度声明与仲裁

```rust
WidthMode::Default          // 壳缺省 320
WidthMode::Preferred(u32)   // 期望值，仍被夹
WidthMode::OpenMax          // 取上限（主体的 70%）
WidthMode::MatchContent     // 占满：窗口宽 − 侧栏宽，不吃 70% 上限
```

仲裁优先级固定：`OpenMax > MatchContent > Preferred > Default`，除占满档外统一 `clamp(DETAIL_MIN 240, 主体 × 0.7)`。显示谁就用谁的声明宽，插件不要命令式改宽度。

占满档的实现方式是内容栏这一轮 `visible() == false`：槽不占位，面板实体、活动条目、视图状态全部保留，`collapse` 之后原样出现。所以「占满」不是关闭。

### 三种操作，语义不能混

| 操作 | 语义 | 槽位 | 条目去向 |
|---|---|---|---|
| `open_detail(id)` | 显示该条目，池中有则取出复用 | 占位 | 显示位 |
| `close_detail()` | 关闭当前条目 | 让出整条槽，内容栏铺满 | 回池 |
| `expand_detail()` / `collapse_detail()` | 占满 / 回常规宽 | 只变宽度 | 不动 |

把「关闭」做成「收起」是这套设计里最常被做坏的地方：关闭必须让条目回池、轨道消失；占满必须让条目留在显示位。

### 池规则

- 容量缺省 8（`DetailDeck::with_capacity`），按最近使用淘汰，淘汰即真正卸载、实体销毁。
- 池只保留视图上下文（滚动位置、选中行、未提交输入）；业务数据归插件自己的服务，禁止把池当数据层。
- `update(entry)` 用最新声明覆盖同 id 条目（改标题、宽度、工具），不会重建视图；`remove(id)` 会同时把条目从显示位与池摘掉。

## 联动规则：向下单向

```text
侧栏 Nav 行点击 → 选中 + 激活同名 Content（+ 若存在同名 Detail 则打开）
Content 切换   → 不驱动 Detail
```

需要「跟着内容开详情」的插件：在内容切换处自己调 `open_detail`，控制权留在插件侧。壳不做隐式替换，否则池里的条目会被无预警换出。

## 栏头工具

```rust
app.toolbar().entry(
    ToolbarEntry::new("mark-read", Slot::Trailing, View::new(|_, cx| cx.new(|_| MarkRead).into()))
        .in_detail()          // 缺省落内容栏头；落在详情栏头要显式声明
        .owned_by("mail-42"), // 仅当该栏当前条目 == owner 时出现；省略则恒显
);
```

- 栏位（`surface`）必须选：不选会让同一个按钮同时出现在两个头部。
- `owned_by` 的实测边界：`visible_in` 拿 owner 与该栏当前条目 id 比对，而启动期校验一律拿 **detail** 条目表查 owner。两条合起来的结果是——归属式工具只对详情栏可用（owner 写详情条目 id）；挂在内容栏头的工具给出 owner 必然校验失败，只能不给 owner 恒显。
- 工具轨高 48 同时是窗口拖动带；条目一律 28×28 图标按钮，带文字的只在 trailing 区确有文字时用。

## 纪律边界

- 自绘内容区或详情区的任何控件前先过 `hullo-shell-integration` 的「自绘前先查 gpui-kit」表：`button` / `tab` / `list` / `table` / `empty` / `separator` 都有现成组件。
- 禁止在视图里改活动条目/显示位：`activate_content` / `open_detail` / `close_detail` 走 `ShellHost`。
- 禁止让 Content 与 Detail 互相驱动：唯一允许的是宿主显式调用。
- 禁止自己实现详情宽度动画：壳按宽度档切换，动画只动宽度、不动内容透明度。
- 禁止把 `MatchContent` 当「宽一点的 Preferred」：它语义是让内容栏这一轮不参与布局。

## 失败模式

- 现象：详情关闭后再打开，滚动位置和输入内容都没了。原因：条目走了 `remove` 或池已淘汰，不是 `close_detail`。动作：用 `close_detail` 让它回池；池容量按需 `set_capacity`。
- 现象：详情 width 声明了 360，实际显示 900。原因：`Preferred` 被夹到 `min(360, 主体×0.7)`；或窗口宽大导致上限更高但另一条 `OpenMax` 占了显示位。动作：核对当前显示条目的声明，仲裁只看显示位那一个。
- 现象：点了占满，用户以为关掉了详情。原因：占满被实现成关闭。动作：占满走 `expand_detail`，内容栏 `visible()==false`，`collapse` 可复原。
- 现象：`DanglingRef { from: "detail", field: "owner" }`。原因：owner 写了一个还没注册的 content id。动作：先 `app.content().entry(...)` 再注册 detail。
- 现象：内容区顶部有两个标题。原因：视图自己画了标题。动作：删掉视图内标题，交给栏头。
