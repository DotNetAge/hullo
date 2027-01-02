---
name: hullo-plugin-authoring
description: 从零写一个 hullo 插件：选面、写 declare、建视图、接意图、用事件总线做插件间通报、装配自测。当要「给 hullo 应用加一个功能、写一个 hullo 插件、插件怎么声明侧栏和内容、插件怎么拿到壳、插件写完不显示」时使用；提到 hullo 插件、Plugin trait、declare、install 时主动使用。
metadata:
  name_zh: hullo 插件编写
  version: 1.2.0
  author: Ray
---

# hullo 插件编写

## 何时使用

- 给已有 hullo 应用加一个新的业务功能（一面或多面）
- 把一个已有模块改造成插件
- 插件装上了但界面没变、点了没反应、启动校验不过

面的数据结构细节不在本文：侧栏 → `hullo-sidebar`，内容与详情 → `hullo-content-detail`，浮层与设置 → `hullo-overlays-and-prefs`，宿主与校验 → `hullo-shell-integration`。

## 前提事实：插件是源码，编译期链接

- 插件通过 `app.install(impl Plugin + 'static)` 装箱进二进制，与进程同寿命。
- 没有热插拔、没有卸载、没有插件清单文件，也没有运行期加载代码的入口。
- 「加一个插件」= 加一个模块 + 在宿主 `initialize` 里 `install` + 重新编译。
- 需要运行期可变的部分（权限下发、动态菜单）用注册表的运行期增删表达，不是加载代码。

## S1 最小可编译插件（照抄可跑）

```rust
// crates/app/src/plugins/notes.rs
use hullo::gpui_kit::assets::IconName;
use hullo::gpui_kit::component::h_flex;
use hullo::gpui_kit::*;
use hullo::surfaces::{ContentEntry, DetailEntry, Row, Section, WidthMode};
use hullo::{App, Plugin, StartupError, View};

pub struct Notes;

impl Plugin for Notes {
    fn declare(&self, app: &mut App) -> Result<(), StartupError> {
        app.sidebar()
            .section(Section::new("notes").title("笔记").order(10))
            .row(Row::nav("notes-all", "全部笔记").icon(IconName::Notebook));

        app.content().entry(
            ContentEntry::new("notes-all", View::new(|_, cx| cx.new(|_| NotesView).into()))
                .title("全部笔记")
                .order(10),
        );

        app.detail().entry(
            DetailEntry::new("note-detail", "笔记", View::new(|_, cx| cx.new(|_| NoteView).into()))
                .icon(IconName::FileText)
                .width(WidthMode::Preferred(360)),
        );
        Ok(())
    }
}

struct NotesView;

impl Render for NotesView {
    fn render(&mut self, _: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        h_flex().size_full().p_4().child(div().text_sm().child("还没有笔记"))
    }
}

struct NoteView;

impl Render for NoteView {
    fn render(&mut self, _: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full().p_4().child(div().text_sm().child("选中一条笔记"))
    }
}
```

宿主侧接上：

```rust
impl AppEntry for Workspace {
    fn initialize(&mut self, app: &mut App) -> Result<(), StartupError> {
        app.install(crate::plugins::notes::Notes);
        Ok(())
    }
}
```

四件事必须对上：`Row::nav` 的 id 与 `ContentEntry` 的 id 同名（联动）、`ContentEntry` 至少一个（否则界面空）、`title` 给栏头用、`View` 用工厂。

### 稳定 id 契约

id 不只是防撞键，也是测试、脚本与 Agent 寻址一个面的名字；改名等于破坏调用方。

- 语义命名 + 插件前缀：`notes-all`、`thread-1842`，不用 `row-3`、`tab-0` 这类位置下标；动态行用「前缀 + 稳定业务键」。
- 全局唯一：节、行、内容、详情、工具条各用前缀区分；壳只查节内行 id 重名，跨节同名不报，靠插件自觉。
- 已交付或写进测试、技能的 id 是兼容性承诺，不改名；新增用编号后缀，不复用旧 id。
- 自定义视图（`Section::custom`、`SidebarContent`）与视图内按钮、输入框不在注册表里，同样按这套规则起 id。

## S2 选面

| 用户要的 | 注册到 | 需要读 |
|---|---|---|
| 左侧导航入口 | `app.sidebar()` 的 `Row::nav` + 同名 `ContentEntry` | `hullo-sidebar` |
| 主工作面 | `app.content()` | `hullo-content-detail` |
| 并排细节轨道 | `app.detail()`（`owner` 指向上面的内容 id） | `hullo-content-detail` |
| 栏头一个小按钮 | `app.toolbar()` | `hullo-content-detail` |
| 编辑表单 / 长文工作面 | `app.sheet()` 或 `ShellHost::open_sheet` | `hullo-overlays-and-prefs` |
| 打断确认 | `app.overlay()` 的 `Modal` | `hullo-overlays-and-prefs` |
| 设置开关 | `app.settings()` 的 `PrefRow` | `hullo-overlays-and-prefs` |
| 独立小窗 | `app.floater()` | `hullo-overlays-and-prefs` |

只加一个入口不需要自己画布局：导航行 + 内容条目就是最省的一套。

## S3 视图要发意图

壳在装配期不存在，插件在 `declare` 里取槽，把槽交给视图：

```rust
use hullo::{HostSlot, Id};   // 槽类型实际是 Rc<RefCell<Option<Rc<dyn ShellHost>>>>

pub struct Notes { slot: HostSlot }

impl Plugin for Notes {
    fn declare(&self, app: &mut App) -> Result<(), StartupError> {
        let slot = self.slot.clone();
        app.content().entry(ContentEntry::new(
            "notes-all",
            View::new(move |_, cx| {
                cx.new(|_| NotesView { slot: slot.clone() }).into()
            }),
        ).title("全部笔记"));
        Ok(())
    }
}
```

```rust
// 视图里
if let Some(host) = self.slot.borrow().clone() {
    host.open_detail(Id::from("note-detail"), cx).ok();
}
```

- 每次都从槽里取，`None` 时什么也不做；不要缓存 `Rc<dyn ShellHost>`（壳销毁后是悬空）。
- `mount` 阶段 `app.services().shell_host()` 仍是 `None`——壳在 `mount` 之后才建，只有 `HostSlot` 这条是通的。
- 插件之间互调能力走 `app.services().provide(Rc::new(MyService{..}))` 与 `optional::<MyService>()`；同类型重复 `provide` 直接 `AlreadyProvided`。

## S4 视图自己带状态

```rust
struct NotesView { slot: HostSlot, selected: Option<Id> }

impl Render for NotesView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let on_pick = cx.listener(|this: &mut Self, id: Id, _: &ClickEvent, cx: &mut Context<Self>| {
            this.selected = Some(id);
            cx.notify();
        });
        /* 行点击调 on_pick(id) */
    }
}
```

- 视图状态放在实体里；不要往注册表里塞可变状态，注册表是装配期的。
- 需要订阅别人的实体用 `cx.subscribe` / `observe`；壳不对外发「内容已切换」事件，跟随切换只能在自己发 `activate_content` 的地方同步更新。

## S5 插件间通报：事件总线

这是插件之间最主要的扩展点。能力取用走服务（`services().provide/require`，同步请求-应答，两边必须共享 trait）；「这件事发生了，谁在意谁处理」走事件总线——发布方不认识接收方，接收方不认识发布方，两边不共享任何类型。一个插件想插进别人的流程，不需要对方改一行代码，订阅那个名字就行；发布方多一个关心者，也不用改一行代码。

### 形态：名字 + 具名参数

事件只有一个形态：**名字 + 若干具名参数**。不为每个事件定义一个类型，不用继承，不用注册——框架自己就不生产事件（它也不知道你的业务里会发生什么），名字由发布方定，谁在意谁按名字订阅。参数是「参数名 → 值」，和发一条 Redis 消息同一形态：发布方给什么，接收方就按参数名取什么。值可以是任意 `'static` 类型；只当字符串用也完全够（参数名本身就是字符串）。

**命名描述「发生了什么」，不描述「谁来处理」**：`file_opened` 可以，`open_in_explorer` 不行——后者把接收方的名字写进了契约，等于发布方替接收方选了宿主，多一个接收方（历史面板、预览器）名字就不对了。框架不管名字怎么起，也不要往里加任何前缀或别人的名字。同一族动作用同类动作，不要按文件类型分家（不需要 `file_opened_md` / `file_opened_img`）：文件类型由接收方按扩展名自己判，事件只带路径。

**参数只放值，不放活句柄**：字符串、路径、id、枚举、小的值对象都可以；不要把 `Rc<某插件实体>` 塞进去——那等于让接收方依赖发布方的类型，强依赖又回来了。要拿活对象，走服务表。

```rust
// 发布方：任何拿到 Rc<Events> 的地方，只说这里发生了什么、带什么参数
let handled = app.events().emit(Event::new("file_opened").with("path", path), cx);

// 接收方：mount 里按名字订阅，处理函数拿 &mut gpui::App
let events = app.events();
let sub = events.on("file_opened", |event, cx| {
    // 需要参数就按名字 + 类型取；取不到就是 None
    let Some(path) = event.arg::<PathBuf>("path") else { return };
    // 这里可以 entity.update(cx, ..) 触发重绘，也可以再 emit 别的事件
    let _ = path;
});
```

**把名字和参数名写成常量交给两边引用**，别在两边各抄一遍字符串：

```rust
// 发布方 crate
pub const FILE_OPENED: &str = "file_opened";
pub const FILE_OPENED_PATH: &str = "path";
```

### API 一览

| 调用 | 作用 |
| --- | --- |
| `Event::new(名字)` | 起一个事件 |
| `.with(参数名, 值)` | 加具名参数，值任意 `'static`；同名后加的覆盖先加的 |
| `.with_shared(参数名, Rc<dyn Any>)` | 值已经是 `Rc` 时用它 |
| `event.name()` / `has_args()` / `arg_names()` / `has_arg(名)` | 看这是什么事件、带没带某个参数 |
| `event.arg::<T>(名)` / `arg_rc::<T>(名)` / `str(名)` | 按名字取值；`str` 是值本来就是 `String` 的简写 |
| `events.on(名字, 处理函数)` | 订阅；返回 `Subscription` |
| `events.on(ANY, 处理函数)` | 通配订阅，收全部事件，只给观察者 |
| `events.emit(&event, cx)` | 发布，同步分派，返回处理者个数 |
| `events.subscriber_count(名)` / `has_subscribers(名)` | 诊断：有没有人关心 |
| `sub.cancel()` / 丢掉 `sub` | 退订 |

### 规矩

- 取总线只有一条路：`app.events()`（`App::new` 登记的第一个服务，`declare` 阶段就能订阅）。
- 发布是同步分派，在发布方线程上跑完才返回；没人订阅时返回 0，事件被丢掉，**不是错误**。名字拼错在运行期同样不报错，开发期用 `has_subscribers` 自查。
- 接收方要自己判参数有没有、是不是自己要的：`arg` / `str` 取不到就是 `None`，别 unwrap。发布方以后加了参数，老接收方取不到新参数也不会坏。
- 要「迟到的订阅也能收到」，接收方自己留待办槽（例：先把待打开的文件存一份，视图建好后取走），不要指望总线缓存。
- 只观察、不参与业务分派的地方（监控台、日志面板）订阅 `ANY`（`"*"`），它全收、永远最后收到；业务插件不要用它图省事。
- 发布时先拷贝订阅者名单再逐个调用，所以处理函数里再发布、再订阅都不会撞借用。

### 加一个关心者时改哪里

这正是它作为扩展点的意义：

1. 新插件在自己 `mount` 里 `events.on(FILE_OPENED, ..)`，取 `path`，做自己的事（开预览、记历史、上报统计）。
2. 发布方（explorer）一行不改；原有接收方也一行不改。
3. 需要新参数时，由发布方加 `.with(新参数名, 值)` 并把它写进自己常量与文档；不需要的接收方照旧，需要的接收方自己取。

### 凭据即寿命（最容易静默失效的一条）

`Subscription` 一 Drop 就退订，**订阅必须挂在寿命等于壳的对象上**：

- 常驻订阅 → 塞进一个空壳服务：`app.services().provide(Rc::new(Bridge { _subscription: sub }))`。
- 视图级订阅 → 放进视图实体字段（`view._sub = Some(events.on(FILE_OPENED, ...))`），视图活着就有效。
- **不要存在插件结构体字段里**：插件实例在壳创建（`App::into_parts`）时被丢弃，订阅随之退订，此后 `emit` 恒返 0，且没有任何报错。

## S6 装配与自测

```bash
cargo check -p <宿主 crate>
cargo run -p <宿主 crate>
```

- 启动失败先对照 `hullo-shell-integration` 的 `StartupError` 定位表，不要靠改代码试。
- 需要验某一种形态（收起、占满、压抽屉）时用环境变量开一段临时分支；形态本身要在正常路径上可复现，别把开关当功能。

## 插件自检八条

1. id 符合 S1「稳定 id 契约」：插件前缀、语义命名、不用位置下标、已交付不改名。
2. 每个 `Row::nav` 都有同名 `ContentEntry`；`Action` 行不用（壳不调它的回调）。
3. `DetailEntry::owner` 指向已注册的 content id；工具条目的 owner 指向 detail id。
4. 视图里没有标题栏；标题给 `ContentEntry::title` / `DetailEntry::title`。
5. 颜色取 `cx.theme()`，尺寸取 `hullo::ui::*` 常量或组件尺寸档。
6. 自绘前先过 `hullo-shell-integration` 的「自绘前先查 gpui-kit」表。
7. `declare` 里没有 I/O、没有建实体。
8. 插件能单独删掉（只删模块 + 一行 install）而不破坏编译。
9. 订阅凭据挂在服务或视图实体上，不在插件结构体字段里；验收看 `emit` 返回值不再为 0。

## 纪律边界

- 禁止把插件写成「改壳代码」：壳的 `panels.rs` / `render.rs` 不是插件扩展点。
- 禁止跨插件直接引用对方的实体或注册表；要共享就走 `services`。
- 禁止为一个视觉分组注册多个 `Section`：一节里的行由多个来源贡献时用 `section().row()` 追加，不要各注册一节拼外观。
- 禁止在插件里读环境变量决定产品行为（形态开关只用于验证）。

## 失败模式

- 现象：插件装了，侧栏有行、点它内容不切换。原因：行 id 与 `ContentEntry` id 不同名。动作：对齐 id。
- 现象：界面一片空。原因：只注册了 detail/floater，没有 content 条目，活动条目为空。动作：至少一个 content 条目并 `activate`。
- 现象：`StartupError::DanglingRef`。原因：引用方先注册了。动作：先 content、再 detail、再 toolbar。
- 现象：视图里点击无反应。原因：回调没走 `cx.listener`，或元素没有可点区域。动作：用 `cx.listener` 并给元素 `on_click`。
- 现象：`mount` 里 `shell_host()` 是 `None`。原因：壳尚未构造。动作：改用 `declare` 里取的 `HostSlot`。
- 现象：图标位置空白。原因：资产源不含该图标。动作：宿主改用 `AllAssets` 或自建 `icon_assets!`。
- 现象：`mount` 里订阅成功（`subscriber_count` 为 1），几百毫秒后 `emit` 返回 0，事件像没发出去。原因：凭据存在插件结构体字段里，插件实例随壳创建被丢弃。动作：凭据交给常驻服务（`provide(Rc::new(Bridge { _subscription }))`）或视图实体。
- 现象：接收方比发布方晚出现，早期事件全丢。原因：没有订阅者时事件被丢弃。动作：接收方留待办槽，视图建好后取走。
