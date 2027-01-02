---
name: hullo-shell-integration
description: 用 hullo 三栏母版搭 GPUI 桌面应用、写插件、接壳的意图服务。当要「新建 hullo 宿主、加一个 hullo 插件、ShellHost 怎么调、视图里怎么拿到壳、StartupError 怎么修、hullo 启动不起来」时使用；提到 hullo、三栏母版、插件装配时主动使用。
metadata:
  name_zh: hullo 宿主接壳
  version: 1.1.0
  author: Ray
---

# hullo 宿主接壳

## 何时使用

- 新建一个基于 hullo 的桌面应用，或给现有宿主加一个插件/一个面
- 视图里要切内容、开详情、压抽屉，不知道调什么
- 启动报 `StartupError`，要定位是哪条契约不成立
- 侧栏/内容/详情的数据结构细节 → 读 `hullo-sidebar`、`hullo-content-detail`；浮层与设置 → `hullo-overlays-and-prefs`

## 五条事实底座

1. hullo 只给骨架：三栏（Sidebar / Content / Detail）+ 四个覆盖面（Toolbar / Overlay / Sheet / Floater）+ 设置。壳内没有任何预制条目。
2. 写入权：`active` / `displayed` / `collapsed` / 宽度 / 池只有壳能写。宿主只能「注册条目」与「经 `ShellHost` 发意图」。
3. 颜色只取 `cx.theme()`，几何只取 `hullo::ui::*` 常量（`SIDEBAR_WIDTH 248`、`RAIL_WIDTH 100`、`DETAIL_WIDTH 320`、`HEADER_HEIGHT 48`、`ROW_HEIGHT 36`）。两处都不写字面值。
4. 侧栏 `RowKind::Nav` 行的 id 与 content 条目 id 同名时壳自动联动：点行 → 选中该行 + 激活同名内容 + 若存在同名 detail 则打开它。这是便利规则，不是契约。
5. 视图是工厂 `View`，不是 `AnyView`：实体在真正入树时才建，Content 的活动条目建一次后保活。

## 自绘前先查 gpui-kit（本仓第一纪律）

任何「做一个控件 / 交互 / 容器」的念头，先过这张表；命中即用组件，禁止自绘。

| 需求 | 组件（`gpui_kit::component::<module>`） |
|---|---|
| 按钮、图标按钮、工具条 | `button`、`toolbar` |
| 侧栏、导航树 | `sidebar`（本仓再导出为 `hullo::sidebar_kit`）、`tree` |
| 列表、虚拟列表、可搜索列表 | `list`、`virtual_list`、`searchable_list` |
| 表格 | `table` |
| 标签页 | `tab` |
| 表单：输入、选择、组合框、复选、单选、开关、滑块、步进 | `input`、`select`、`combobox`、`checkbox`、`radio`、`switch`、`slider`、`stepper` |
| 弹层：对话框、弹出层、悬浮卡、菜单、命令面板 | `dialog`、`popover`、`hover_card`、`menu`、`command` |
| 反馈：通知、提示条、空态、骨架、加载、进度、评级 | `notification`、`alert`、`empty`、`skeleton`、`spinner`、`progress`、`rating` |
| 结构：折叠、手风琴、分隔、分组框、可调尺寸 | `collapsible`、`accordion`、`separator`、`group_box`、`resizable` |
| 窗口与外壳 | `title_bar`、`window_border`、`dock` |
| 文本与装饰：文本、图标、快捷键、徽标、标签、链接 | `text`、`icon`、`kbd`、`badge`、`tag`、`label`、`link` |

- 模块名以 `vendor/gpui-component/src/component/` 的目录与文件为准（目录是模块，同名文件是单文件模块）。
- 用 `h_flex` / `v_flex` / `div` 加手写 hover、hitbox、动画去拼一个已有组件的能力面（键盘导航、无障碍角色、焦点环、徽标后缀），判为违规。
- 组件默认值不合规格时改 patch，不改实现：`[patch.crates-io] gpui-component = { path = "vendor/gpui-component" }`，只加一个入口，默认值保持不变（先例：`Sidebar::collapsed_width`）。
- 判定「能不能用」只认源码，不认文档与印象：把「不合」落到具体行号，再决定 patch 还是替代。
- 唯一已知例外：壳私有原语 `PanelHeader`（内容栏与详情栏共用的栏头），画在 Dock 面板内部，没有等价组件。除它之外壳里不该出现第二个自绘控件。

## 核心决策路由

### S1 起一个最小宿主

```rust
use hullo::{App, AppEntry, Plugin, PluginError, StartupError, View, run_with_assets};

struct Core;
impl Plugin for Core {
    fn declare(&self, app: &mut App) -> Result<(), StartupError> {
        app.sidebar().title("app");
        Ok(())
    }
    fn mount(&self, _app: &mut App, _cx: &mut hullo::gpui_kit::App) -> Result<(), PluginError> {
        Ok(())
    }
}

struct Host;
impl AppEntry for Host {
    fn initialize(&mut self, app: &mut App) -> Result<(), StartupError> {
        app.install(Core);
        Ok(())
    }
}

fn main() {
    let _ = run_with_assets(Host, hullo::gpui_kit::assets::AllAssets);
}
```

- 资产源决定图标能画出多少：默认 `gpui_kit::assets::Assets` 只打包常用图标；用 `Mail` / `Send` / `Archive` / `PenLine` 这类图标必须换 `AllAssets` 或用 `icon_assets!` 拼自有源。缺图标的表现是「位置在、什么都不画」，不是编译错误。
- 主题与窗口参数由壳给（1280×840、隐藏标题栏、窗口级 blur、交通灯 16/18）：宿主不写 `WindowOptions`。

### S2 `declare` 与 `mount` 的分工

| 步骤 | 时机 | 允许 | 禁止 |
|---|---|---|---|
| `declare` | 开窗前，逐插件顺序跑完，随后统一 `validate` | 写八个注册表、设初始状态 | I/O、建实体、订阅 |
| `mount` | 窗口存在后，`cx` 可用 | 建 Entity、订阅、后台任务、`app.services()` 注册 | 直接改编排状态 |

- `mount` 失败只降级该插件：壳打 `hullo: {err}` 后照常开窗。
- `declare` 失败或 `validate` 失败：整窗不启动，进程退出。
- 没有 `unmount`。订阅与任务放插件自己拥有的结构体里，Drop 即收尾。

### S3 注册入口与视图工厂

```rust
app.sidebar(); app.content(); app.detail(); app.toolbar();
app.overlay(); app.sheet(); app.floater(); app.settings();

View::new(|_, cx| cx.new(|_| InboxView).into())   // 也可写成 (|_, cx| ...).into()
```

各面的数据结构与固有行为见另外三个技能。这里只记一条：不要为了「拿得到实体」而绕过 `View` 直接 `AnyView`，那样条目的建/销时机就归宿主而不是壳了。

### S4 视图里怎么拿壳

壳在装配期还不存在，所以走延迟槽 `HostSlot`（`Rc<RefCell<Option<Rc<dyn ShellHost>>>>`）：

```rust
let slot = app.host_slot(); // declare 阶段取一次，交给视图
// 视图/回调里
if let Some(host) = slot.borrow().clone() {
    host.activate_content(hullo::Id::from("drafts"), cx).ok();
}
```

- `ShellHost` 所有方法收 `&self` + `&mut App`，GPUI 事件回调里本来就有 `cx`。
- 壳销毁时槽被清空，视图不会拿到悬空句柄；因此每次都从槽取，不要缓存 `Rc<dyn ShellHost>`。
- 在壳自己的渲染路径里改壳需要延迟执行，`open_sheet` / `close_sheet` 已在内部处理，宿主不用包。

### S5 运行期意图清单

```rust
trait ShellHost {
    fn open_detail(&self, id: Id, cx) -> Result<(), ShellError>;
    fn close_detail(&self, cx) -> Result<(), ShellError>;
    fn collapse_detail(&self, cx) -> Result<(), ShellError>;
    fn expand_detail(&self, cx) -> Result<(), ShellError>;
    fn open_sheet(&self, entry: SheetEntry, cx) -> Result<(), ShellError>;
    fn close_sheet(&self, id: Id, cx) -> Result<(), ShellError>;
    fn activate_content(&self, id: Id, cx) -> Result<(), ShellError>;
    fn toggle_sidebar_compact(&self, cx) -> Result<(), ShellError>;
    fn displayed_detail(&self, cx) -> Option<Id>;
}
```

`ShellError` 是「这次请求没生效」，应用照常运行：`NotFound(id)` 表示条目不存在；`ShellGone` 表示壳已销毁。

### S6 装配期预置初始形态

```rust
app.sidebar().select("inbox");   // 初始选中行
hullo::activate(app, "inbox");   // 首个活动内容
hullo::show_detail(app, "inbox"); // 预置详情显示位（不等于占满）
hullo::expand_detail(app);        // 详情一开场占满；无显示位时无效
app.sheet().push(entry);          // 开场压一层抽屉
```

### S7 `StartupError` 定位表

| 错误 | 触发 | 修法 |
|---|---|---|
| `DuplicateId { surface: "sidebar" }` | 节 id 重复；行 id 只在节内查重，跨节同名不报 | 节 id 唯一；行 id 跨节全局唯一靠宿主自觉 |
| `DuplicateId { surface: "content" }` / `"detail"` | 条目 id 重复 | 每个面内 id 唯一 |
| `DanglingRef { from: "detail", field: "owner" }` | 详情 owner 指向不存在的 content 条目 | 先注册 content，再注册 detail |
| `DanglingRef { from: "toolbar", field: "owner" }` | 工具条目 owner 指向不存在的 **detail** 条目 | owner 对的是 detail id，不是 content id |
| `DanglingRef { from: "settings", field: "page" }` | 设置行指向不存在的页 | 先 `page()`，再 `row().on_page()` |
| `Entry(msg)` | 宿主 `initialize` 自身失败 | 按 msg 修宿主代码 |
| `MutuallyExclusive` | 第二个 modal | 只有 `OverlayRegistry::modal` 的 `debug_assert` 会报，release 不拦，validate 不查 |

引用方永远后注册：详情条目先 `entry()`，再给它挂 `tool()` / toolbar 条目。

行 id 只在节内查重：跨节同名 `validate` 不报错，但会撞测试与 Agent 的寻址，宿主按全局唯一起名。

## 纪律边界

- 禁止在 `declare` 里做 I/O 或建实体。
- 禁止写死颜色与像素；改宽度先改 `ui.rs` 三个常量，`state.rs` 的仲裁与槽宽都引用它们。
- 禁止让插件直接写编排状态（宽度档、显隐、显示位、池），一律走 `ShellHost`。
- 禁止在内容/详情视图里再画一次标题栏：标题由栏头渲染，自己再画会出现两个标题。
- 插件自有能力走 `app.services()` 注册；缺服务时调用方得 `ServiceError`，壳不代劳提示。

## 失败模式

- 现象：图标位置空白。原因：资产源不含该图标。动作：换 `AllAssets` 或自建 `icon_assets!`。
- 现象：点侧栏行内容不切换。原因：行 id 与 content 条目 id 不同名，或该行是 `Action` 行（回调不被壳调用）。动作：对齐 id；动作行改用侧栏整栏内容，见 `hullo-sidebar`。
- 现象：`slot.borrow()` 恒为 `None`。原因：在壳创建前取的，或壳已销毁。动作：只在使用点取值，`None` 时不做任何事，禁止 `unwrap`。
- 现象：`cargo check` 过、窗口一片空。原因：条目只声明没注册内容，`validate` 通过但无活动条目。动作：至少注册一个 content 条目并 `select`/`activate`。
