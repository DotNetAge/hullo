# hullo 设计

> 一个本地化、高性能的 Rust 桌面应用外壳：固定三栏母版 + 插件装配。

| 项 | 值 |
|---|---|
| 名称 | hullo（船体） |
| 形态 | Rust 库（crate） |
| 渲染底座 | GPUI |
| 控件与主题底座 | GPUI Kit |
| 目标平台 | macOS 优先，Windows / Linux 同源可移植 |
| 文档体系 | 本文（总体）· `DESIGN-SURFACES.md`（面）· `DESIGN-UI.md`（视觉与实现） |

**文档分工**

| 文档 | 回答什么 |
|---|---|
| `DESIGN.md` | 这是什么、为什么这样分层、每层职责与接口、装配时序、契约与扩展点 |
| `DESIGN-SURFACES.md` | 八个面各自的数据结构、行为规则、以及用 GPUI 怎么写出来 |
| `DESIGN-UI.md` | 视觉规范：几何、主题、字体、颜色、动效，以及每个面的界面实现约束 |

阅读顺序：先本文建立骨架，再按面查行为契约，最后按视觉规范落地。

---

# 第一部分 · 总：hullo 是什么

## 一、定位

**一句话**：任何桌面应用引入 hullo，就得到一个原生、快速、外观固定的三栏主界面，并且可以用插件的方式往里填功能。

三栏指 Sidebar / Content / Detail：左侧导航、中间主工作面、右侧并排详情。这个形态不是发明——Finder、Mail、Xcode、App Store 都是这个结构。它的价值在于用户零学习成本，而开发者不必反复实现同一套布局、折叠、拖拽与焦点逻辑。

除三栏外，壳还固有提供四个覆盖面（Toolbar / Overlay / Sheet / Floater）与一个设置面（Settings）。它们是壳的资产，不是可选项：宿主不注册内容就等于空着，也不需要自己另造一套。

**它解决的问题，按优先级**

| 问题 | hullo 的答案 |
|---|---|
| 每个新项目都要重写三栏布局、折叠、拖宽度、焦点归属 | 壳内建，宿主零成本获得 |
| 插件式扩展总要临时发明一套注册机制 | 八个面各有注册表，形态固定、校验前置 |
| 产品之间观感各异，品牌一致性靠人盯 | 固定几何母版 + 亮暗两套主题 |
| 跨插件通信最后退化成互相直接引用 | 唯一通道是类型化的服务桥 |
| 插件卸载后资源残留、事件继续触发 | 作用域统一回收，卸载即断 |

**最小可用宿主**

```rust
use hullo::prelude::*;

struct Workspace;

impl AppEntry for Workspace {
    fn initialize(&mut self, app: &mut App) -> Result<(), StartupError> {
        app.sidebar()
            .section(Section::new("work").title("工作区"))
            .row(Row::nav("inbox", "收件箱").icon("inbox"))
            .row(Row::nav("drafts", "草稿").icon("file-text"))
            .row(Row::button("compose", "写邮件").icon("pen"));

        app.content()
            .entry(ContentEntry::new("inbox", InboxView::new))
            .entry(ContentEntry::new("drafts", DraftsView::new));

        Ok(())
    }
}

fn main() -> hullo::Result {
    hullo::run(Workspace)
}
```

这几行之后，用户已拥有一个能折叠侧栏、能切换主视图、能拖宽度、支持亮暗主题、键盘与焦点都正确的桌面窗口。

## 二、设计原则

**一、壳提供结构，不提供业务。**

壳知道“有一个侧栏、中间有一个活动视图、右侧有一条轨道”，不知道侧栏里装的是邮件还是日志。业务词进公开 API 就是设计事故——用 hullo 做数据库客户端、日志分析器、文件管理器，壳代码零改动。

**二、零文案壳。**

骨架里不出现任何一句话。标题、按钮文字、空态说明全部由注册者提供；不给标题就留白，壳不自造兜底文案。壳一旦自带文案，换个产品就得改框架，它就不再是框架。

**三、状态只有壳能写。**

活动条目、Detail 显示谁、谁在池里、各栏宽度与折叠，这些是事实，唯一持有者是壳。插件只能注册条目、发起意图。意图可以失败、可以排队；状态不允许有第二个持有者。

**四、唯一的耦合是服务。**

插件之间不互相引用。A 想用 B 的能力，就从服务表按类型取 B 的服务契约，对着 trait 编程——`require` 是本设计中唯一用于能力调用/请求-应答的跨插件耦合；通报类的一对多广播另算（§9.5 事件总线，不发请求、不收应答）。壳只是中介，它不关心这场对话的业务含义。

**五、几何归壳。**

宽度、让位、内边距由壳计算，视图只按壳给的约束填内容。否则每个插件都会自带一套边距，视觉再也统一不了。

## 三、明确不做

- **不是 UI 框架**：渲染由 GPUI 承担，hullo 只负责骨架与装配。
- **不是组件库**：控件来自 GPUI Kit，hullo 只提供五类壳私有原语。
- **不是插件市场**：不内置任何插件，空白启动就是三栏空面。
- **不做布局自定义**：不允许用户拆分、拖出、嵌套面板，三栏是契约；允许的只有拖动分隔条改变栏宽。
- **不做主题定制器**：只有亮、暗两套，外加“跟随系统”的档位。
- **不做多窗口容器**：需要第二个真窗口时由宿主自己开。
- **不做插件动态加载**：当前为编译期链接。换来的是服务取用可编译期校验。
- **不用总线做能力调用**：请求-应答必须走服务表，否则“谁依赖谁”不可见，无法判断一次改动的爆炸半径。仅「这件事发生了」的一对多通报用 §9.5 的事件总线。
- **不提供容器内 popover**：贴着元素的局部浮层由插件在自身视图内渲染。

## 四、技术底座

hullo 站在两层之上，不自造轮子：

| 层 | 提供什么 | hullo 的态度 |
|---|---|---|
| **GPUI** | GPU 加速渲染、布局引擎、元素树、Entity 状态、窗口与事件、焦点与键盘、命中测试、动画 | 全部使用，不封装、不改写 |
| **GPUI Kit** | 75+ 有样式的组件（按钮、输入、表格、树、列表、菜单、页签、浮层、编辑器）、Dock 布局引擎、主题机制、图标、无障碍、动效原语 | 全部使用，只贡献一份主题值与五类壳私有原语 |

这样划分的理由：GPUI 决定“怎么画、怎么响应”，GPUI Kit 决定“控件长什么样、多面板怎么排”，hullo 决定“界面怎么组织、功能怎么装进来”。三层的可替换性不同，混在一起就谁也换不掉。

三栏不是手搓的行容器，而是 Dock 布局树的一列三段的水平分割：侧栏固定宽、内容吃剩余、详情固定宽，随后整块锁定。锁定的语义是禁止重排，分隔条拖宽仍可用——结构因此是契约，宽度仍可调。每栏是一个面板，面板不画自带标题栏、不留内边距，头部由 hullo 自绘。

依赖上只引入 GPUI Kit 的门面 crate——一个依赖即带来 GPUI、基础行为层、组件层与图标集。组件尺寸档、主题键与色值映射，写在 `DESIGN-UI.md`。

除此之外，hullo 不依赖任何内部项目。

---

# 第二部分 · 分：逐层拆解

## 五、总体架构

### 5.1 分层

```
┌────────────────────────────────────────────┐
│ 宿主应用                                    │
│   实现 AppEntry::initialize                 │
└──────────────────┬─────────────────────────┘
                   │ 装配
┌──────────────────▼─────────────────────────┐
│ 壳 Shell                                    │
│   三栏母版 · 八面注册表 · 编排状态            │
│   五类壳私有原语                             │
└───────┬──────────────────────┬─────────────┘
        │ 提供 ShellHost       │ 渲染
┌───────▼───────────┐  ┌───────▼────────────┐
│ 中介者 Mediator    │  │ GPUI + GPUI Kit     │
│   服务表           │  │ 元素 · 组件 · 主题   │
└───────▲───────────┘  └────────────────────┘
        │ 注册 / 取用
┌───────┴────────────────────────────────────┐
│ 插件 Plugin                                 │
│   declare → mount（均可省略）               │
│   资源由插件自己的类型持有                   │
└────────────────────────────────────────────┘
```

依赖方向严格单向：宿主 → 壳 → 中介者 → 插件。反向引用一律不允许。

### 5.2 类图

```mermaid
classDiagram
    class AppEntry {
        <<trait>>
        +initialize(app: &mut App) Result
        +teardown(app: &mut App)
    }

    class App {
        +sidebar() SidebarApi
        +content() ContentApi
        +detail() DetailApi
        +toolbar() ToolbarApi
        +overlay() OverlayApi
        +sheet() SheetApi
        +floater() FloaterApi
        +settings() SettingsApi
        +services() ServiceContext
        +install(plugin) Result
    }

    class Shell {
        -state: ShellState
        -registries: Registries
        +validate() Result
        +render(window, cx) Element
    }

    class ShellState {
        +active_content Option~Id~
        +displayed_detail Option~Id~
        +detail_pool Vec~Id~
        +sidebar_compact bool
        +detail_expanded bool
        +widths Widths
    }

    class Mediator {
        -table Map~TypeId, ServiceRef~
        +provide(key, impl) Result
        +require~T~() Result~T~
        +revoke(key)
    }

    class ShellHost {
        <<trait>>
        +open_detail(id, cx) Result
        +close_detail(cx) Result
        +collapse_detail(cx) Result
        +expand_detail(cx) Result
        +displayed_detail(cx) Option~Id~
        +activate_content(id, cx) Result
        +toggle_sidebar_compact(cx) Result
    }

    class Plugin {
        <<trait>>
        +declare(app) Result
        +mount(app, cx) Result
    }

    AppEntry ..> App : 装配
    App *-- Shell
    App *-- Mediator
    Shell --> ShellState
    Shell ..|> ShellHost : 弱引用实现
    Plugin ..> App : 注册条目
    Plugin ..> Mediator : provide / require
```

三处刻意的设计：

1. **`App` 上没有意图方法**。开 Detail、切 Content 在 `ShellHost` 上，是服务不是入口——宿主与插件用同一条路径，没有特权通道。
2. **`ShellState` 字段全私有**，没有任何 `pub` 写入口。
3. **没有资源作用域容器**。GPUI 的 `Subscription`、`Task`、`Entity` 都是“谁持有谁负责”的类型：插件把订阅存在自己的结构体里，结构体一 drop，订阅即断。再造一层 `PluginScope` 只是把 Rust 的所有权重写一遍，还多一个插件作者可能忘记登记的地方。

### 5.3 一次启动的全景

```mermaid
sequenceDiagram
    participant H as 宿主 main
    participant A as App
    participant S as Shell
    participant M as Mediator
    participant P as 插件

    H->>A: hullo::run(Workspace)
    A->>S: 创建三栏骨架（未渲染）
    A->>M: provide(dyn ShellHost ← 壳弱引用)
    A->>A: AppEntry::initialize()
    loop 按声明顺序
        A->>P: declare(app)  仅注册条目
        A->>P: mount(app, cx)  建立运行时资源
    end
    A->>S: validate()
    alt 校验失败
        S-->>H: StartupError（不开窗）
    else 通过
        A->>S: open_window
        S->>S: 首次布局与渲染
    end
```

关键次序：**壳先建、服务先挂、插件后装、校验通过才开窗**。开窗之后才失败的初始化，用户会看到一个半坏的界面，这类问题最难排查。

---

## 六、宿主入口层：AppEntry

宿主只需要实现一个 trait。

```rust
pub trait AppEntry: Sized + 'static {
    /// 在同一处完成界面装配。可以注册任意多个面的条目。
    fn initialize(&mut self, app: &mut App) -> Result<(), StartupError>;

    /// 壳销毁前的收尾。默认空实现。
    fn teardown(&mut self, app: &mut App) {}
}
```

**只要求一个入口的理由**

框架如果要求宿主分别实现“建侧栏”“建主区”“注册快捷键”，等于把壳的内部结构暴露出去；宿主一旦按错的顺序调用，就会拿到半成品。单个 `initialize` 把装配收敛成一个事务：进去是空壳，出来装配完成，中间不需要关心次序。

**这个入口能做什么、不能做什么**

| 能做 | 不能做 |
|---|---|
| 注册八个面的条目 | 直接改活动条目、栏宽、折叠态 |
| 声明要装哪些插件 | 访问插件内部类型 |
| 作为服务提供方注册自己的服务 | 在装配期间触发渲染或阻塞等待 |
| 经 `ShellHost` 发起意图 | 跨插件直接引用 |

**装配期间禁止异步等待**：装配是同步事务，任何 `await` 都会让“装配是否完成”变成不确定。需要异步准备的数据，在 `mount` 之后由插件加载，界面先出骨架。

---

## 七、壳层：三栏母版

### 7.1 三个栏的职责

| 栏 | 职责 | 内容形态 | 可关闭性 |
|---|---|---|---|
| Sidebar | 导航与入口 | 分节 + 行（数据模型，壳渲染） | 永不关闭，只能在 248 与 rail 之间换宽度 |
| Content | 主工作面 | 视图，同一时刻一个活动条目 | 永不关闭；Detail 占满时整体让位（状态全保、只是不参与该轮布局），Detail 关闭后铺满主体 |
| Detail | 并排详情 | 视图，同一时刻一个显示条目 | 唯一可关闭的栏；关闭后收回池，Content 铺满其区 |

三栏不能同时消失，也没有“整窗空场”这个状态：**Sidebar 与 Content 是母版的骨架，只有 Detail 是可开合的一块**。这是母版契约，不是默认值。

分工判据只有一条：**用户“在哪儿干活”是 Content，“看什么附带信息”是 Detail**。导航是入口不是工作面，所以永远在 Sidebar，即使它内部也有树。

### 7.2 两个轴

三栏的复杂度来自两个正交的轴，混在一起想就绕不出来：

- **横向轴 = 栏宽**。三栏可拖、可折叠，有最小值、最大值与上限策略。这是布局问题。
- **纵向轴 = 轨道与池**。Detail 是一条能收起、能换内容的轨道，条目在“显示位”与“池”之间移动。这是编排问题。

横向轴归几何（`DESIGN-UI.md` 第三节），纵向轴归编排（`DESIGN-SURFACES.md` 第三节）。把纵向的“层”硬塞进横向布局，就会得到“退无可退”这类说不清的规则。

### 7.3 壳持有的编排状态

```rust
struct Layout {
    active_content: Option<Id>,      // 在 Content 注册表里
    displayed_detail: Option<Id>,    // 在 Detail 注册表 + 池里
    sidebar_compact: bool,           // 248 与 rail 两档
    detail_expanded: bool,           // 详情占满主体
    header_visible: bool,
    footer_visible: bool,
    widths: Widths,
}
```

字段全私有。唯一写入口是壳内部的意图处理函数，外部只能经 `ShellHost` 请求。

### 7.4 折叠位与开合

母版里只有两件可变的编排状态，都写在下面的表里；除此之外没有第三个开关。

| 状态 | 含义 | 触发 |
|---|---|---|
| `sidebar_compact` | 侧栏在 248 与 rail 两档之间换宽度，窄档只留图标 | `toggle_sidebar_compact` |
| `detail_expanded` | 详情占满内容区（内容栏整体让位，状态保留） | `expand_detail` / `collapse_detail` |

详情的“有没有”不在这张表里，它由 `displayed_detail` 表达：`open_detail` 有、`close_detail` 无。开合与占满分离——开合决定有没有，展开决定占多大。

**分离要落到两处代码，只改一处等于没改。** 一是打开条目不得顺手置占满（`open_detail` 只动显示位）；二是面板显隐只能看有没有，不能连占满一起看。曾经详情面板的 `visible` 写成 `detail_expanded && 显示位有值`，于是“打开详情”等于“详情不出现”，点开就是空窗——把两件事绑在一个布尔上，任何一个改动都会让另一个失效。

**折叠开关的位置随态走。**展开态它在顶行右端；rail 态顶行那一格会被窗口交通灯压住，开关改由标题格悬停换出。两个态各占一格，壳不把一个按钮硬塞进被系统控件占住的位置。

**Sidebar 与 Content 没有开合位。** 壳不提供、也不实现 `toggle_sidebar` / `toggle_content`：一旦允许用户把骨架栏关掉，母版就退化成“什么都可能空”的容器，三栏体验不复存在。宿主要做聚焦写作这类形态，用 `sidebar_compact` 收窄，而不是隐藏。

状态是“用户意图的存档”，壳不得在窗口尺寸或活动条目变化时擅自更改。

`header_visible` 与 `footer_visible` 是内容栏自身的头部与底部条带，由壳按需设置，不开放意图方法——它们没有“用户随手折叠”的语义。

**宽度档要带动整栏**：换档不只是换内容形态，整条栏的槽宽必须一起换。壳在布局层按当前档位重建一次中心布局（侧栏槽取 100 或 248），让出的宽度由内容栏接住。只换内容不换宽度，看到的是“图标挤在宽栏中间”，那不算折叠。

rail 档取 100 而非更窄，是被承载者定的：三栏由 Dock 的横向 split 承担，它的面板最小宽是 100，更小的请求会被夹到这个值上。写进常量的是实际会发生的那一档。

### 7.5 五类壳私有原语

壳里有一批 GPUI Kit 没有等价物的界面件，必须自己实现，且只用主题 token：

| 原语 | 用途 | 为什么必须自带 |
|---|---|---|
| 侧栏行 | 导航行、动作行、rail 图标盒 | 需要选中语义、rail 自适配、与行数据模型一一对应 |
| 轨道头 | Detail 头部：标题、壳固有按钮组、插件按钮组席位 | 需要与顶部工具轨同高对齐、按条目切换按钮组 |
| 分隔条 | 三栏之间的拖拽手柄 | 需要扩宽命中区、双击重置、折叠态禁用 |
| 顶部工具轨 | Toolbar 十字布局 | 按归属显隐，并承担窗口拖动带 |
| 设置页行 | 标题 + 说明 + 控件三段式 | 统一排版与间距 |

这五类之外，任何控件都取自 GPUI Kit。再造按钮、再造开关，就是给自己造一套平行宇宙。

---

## 八、贡献点层：注册表

### 8.1 三种贡献形态

| 形态 | 适用面 | 注册内容 | 壳的参与度 |
|---|---|---|---|
| **行数据** | Sidebar | id、label、icon、badge、variant | 完全渲染，插件不碰样式 |
| **视图工厂** | Content、Detail、Toolbar、Sheet、Floater、Overlay | 创建视图的闭包 | 只负责放置与显隐 |
| **复合数据** | Settings | 页 + 行 | 渲染页框架，行内交给插件 |

分界不是随意的：**凡是需要与导航语义绑定的，一律数据化**——否则选中态、rail 态、键盘上下移动都要每个插件各写一遍，很快各不相同；**凡是内容形态不可预知的，一律视图工厂**。

### 8.2 八个面

| 面 | 承载 | 关键行为 | 详见 |
|---|---|---|---|
| Sidebar | 分节导航 | 折叠成 rail、节内增删行、头尾固定席位 | `DESIGN-SURFACES.md` §1 |
| Content | 主视图 | 单活动条目、移除回退 | §2 |
| Detail | 并排轨道 | 单条目显示、显示池两态、宽度仲裁 | §3 |
| Toolbar | 顶部工具 | 按归属条目显隐 | §4 |
| Overlay | 模态与横幅 | modal 互斥、banner 堆叠 | §5 |
| Sheet | 全屏抽层 | 栈式覆盖、逐层退出 | §6 |
| Floater | 可拖动浮窗 | 多开、不阻塞 | §7 |
| Settings | 设置页与行 | 内置通用页、页切换 | §8 |

### 8.3 注册规则（八面共同）

1. **区内 id 唯一**，重复即装配错误，不静默覆盖。
2. **排序**：有 `order` 的面按升序、同值按注册先后；Sidebar 行按数组顺序、Sheet 按栈序，二者不消费 `order`。
3. **对外只读**：遍历接口只读，插件拿不到可变引用；变更只能经 `add` / `remove`，由壳自行标记重绘。
4. **归属启动期校验**：任何跨面引用（行 → 内容条目、owner → 内容条目、设置行 → 页）在开窗前校验。
5. **可撤销**：每个 `add` 返回幂等的撤销句柄，注册方不必另记 id。

### 8.4 为什么不是一个通用注册表

八个面的条目类型、行为、校验规则都不同：Sidebar 行必须对应 Content 条目，Sheet 必须栈序，Overlay 的 modal 必须互斥。硬塞进一个泛型注册表，就得在条目里带 `kind` 标记和条件分支，读代码的人要在脑子里跑一遍分派表。

每面一个类型、一套规则，代价是八个结构体，收益是任何一处行为都能在二十行内读完。

---

## 九、中介者层：服务桥

### 9.1 为什么是中介者

设插件数为 N，每个插件平均要与 M 个其他插件协作。

- 直接引用：N×M 条边，每条都是编译期耦合。任意两个插件改接口，整张图都要动。
- 走中介：N 条注册边 + N 条取用边。插件只知道契约与 key，不知道对方是哪个类型。

这就是中介者模式（Mediator）的典型形态：对象间的网状通信收敛为星形，中介只转发、不解释。

**术语说明**：中介者是通行的标准名，服务桥是它在本设计里的具体职责——按类型转发能力。它不是 Bridge 模式（那是抽象与实现的分离），也不是观察者（那是事件广播，只用于「这件事发生了」的通报，见 §9.5，不承担能力调用）。

### 9.2 契约

```rust
pub trait Service: Send + Sync + 'static {}

pub struct ServiceContext { /* 私有 */ }

impl ServiceContext {
    /// 提供方注册。同类型重复提供 = 编程错误，装配期即失败。
    pub fn provide<T>(&self, impl_: Rc<T>) -> Result<(), ServiceError>;

    /// 消费方取用。未提供即返回错误，不 panic、不给空实现。
    pub fn require<T>(&self) -> Result<Rc<T>, ServiceError>;

    /// 可选依赖。拿不到返回 None，属合法用法。
    pub fn optional<T>(&self) -> Option<Rc<T>>;

    /// 提供方卸载时注销。既有句柄仍可用，新取用失败。
    pub fn revoke<T>(&self) -> bool;
}
```

**为什么用类型做 key**

字符串 key 的失败在运行期：拼错一个字母，编译通过，上线才炸。类型 key 把“这个类型没有任何提供方”提前成显式装配错误。

**为什么 key 是具体类型，而不是 trait 对象**

表里存的是 `Rc<dyn Any>`，取用时按 `TypeId` 取回后 downcast。`dyn Any` 可以 downcast 回具体类型 `T`，但**不能** downcast 成一个自定义 trait 对象 `dyn MyService`——Rust 不支持这条转换，硬做只能走不安全代码或引入第三方注册表。因此表的 key 是具体类型；trait 仍是它必须满足的接口，但登记与取用以类型名为准。

代价要认：消费方写 `require::<ClockService>()`，语法上确实看到了提供方的类型名。换来的是全程安全代码、零运行期类型探针。为了不让这层依赖变成“必须 import 提供方实现模块”，提供方把 trait 与它的具体实现放在同一模块导出，消费方只引这个模块即可。

**为什么是 `Rc` 而不是 `Arc`**

服务里装的是界面实体句柄，GPUI 的实体只活在主线程。用 `Arc` 会要求实现方满足 `Send + Sync`，而它们做不到也不该做；真要跨线程的服务，由实现方自己加锁并把锁后的类型登记进来。这也是单线程界面的诚实表达：一个 `Rc` 就让“服务不能跨线程乱传”成为编译期事实。

**为什么返回克隆而不是引用**

从共享表里借出 `&T` 长期持有，会与提供方的可变访问冲突。返回 `Rc<T>` 把生命周期问题变成所有权问题：消费方持一份计数，提供方卸载时句柄仍安全。

**壳的意图服务为什么单独占一个槽**

`ShellHost` 是壳自己的 trait，壳用 `Rc<dyn ShellHost>` 发布它。它不是“某个插件提供的服务”，也没有第二个提供方；更关键的是它需要以 trait 对象形态被调用（消费方不该知道壳的实体类型）。所以它不进按类型查的表，单独一格，取用方法叫 `shell_host()`。

### 9.3 壳自己也是服务提供方

```rust
pub trait ShellHost {
    fn open_detail(&self, id: Id, cx: &mut App) -> Result<(), ShellError>;
    fn close_detail(&self, cx: &mut App) -> Result<(), ShellError>;
    fn collapse_detail(&self, cx: &mut App) -> Result<(), ShellError>;
    fn expand_detail(&self, cx: &mut App) -> Result<(), ShellError>;
    fn activate_content(&self, id: Id, cx: &mut App) -> Result<(), ShellError>;
    fn toggle_sidebar_compact(&self, cx: &mut App) -> Result<(), ShellError>;

    fn displayed_detail(&self, cx: &App) -> Option<Id>;
}
```

这份 trait 里没有 `toggle_sidebar` / `toggle_content`：骨架栏不可关闭（§7.4），所以没有对应的意图可发。第七个方法与其余六个不同，它以 `&App` 读取状态、不产生变更。

**每个方法都要 `&mut App`**

向任何 GPUI 实体发起变更都必须带着应用上下文，这是框架的硬性要求，不是壳的设计选择。它与“开合由外部决定”并不矛盾：**决定权在调用方，执行权在壳**——调用方决定“要不要开”，壳负责把这件事落到实体上。

**不要求 `Send + Sync`**

壳的句柄里装着 `WeakEntity`，它只在主线程有效。加 `Send + Sync` 只会逼出一个永远不成立的约束，或者逼出一个内部加锁却仍然不能跨线程使用的假象。

**为什么 `App` 上不挂这些方法**

如果 `App` 上既有 `detail().entry(...)` 又有 `open_detail(...)`，插件用法就歧义：手里这个是注册表还是控制器？分开后规则很干脆——**注册找 `App`，发起意图找服务**。

**真实代价**：取服务要 `require` 一次并处理错误，比直接调方法多两行。换来的是宿主、插件、未来任何扩展模块走同一条路径，没有“只有宿主能做的事”这种隐性规则。

**句柄必须弱引用**：实现体内部持 `WeakEntity`，升级失败返回 `ShellGone`，而不是 panic 或读已销毁的状态。插件可能比壳活得久（延迟回调、后台任务），这是必备保护。

**粒度可以更窄**：`ShellHost` 可按面拆成 `DetailHost` / `ContentHost` / `PaneHost` 再组合，消费方只取自己需要的那一个。默认给组合 trait，需要窄化时再拆。

**意图的时序**：意图在本轮事件处理结束时落地。某一栏的回调里发起意图时，那一栏正在被更新；意图落地后要广播刷新，又会更新同一栏——同步执行就会撞上“实体正在被更新”。壳因此把落地推迟一拍（挂到当前 effect 队列末尾）：回调返回时栏已退出栈，广播安全。

对调用方的含义只有一条：意图是“已受理”，不是“已生效”。在视图回调里发起意图后，不要在同一次调用里同步读取它刚要求的结果——下一次绘制时状态已经就位。

### 9.4 服务生命周期

| 时机 | 动作 |
|---|---|
| 壳创建后、插件装配前 | `provide::<dyn ShellHost>`（壳的服务最先可用） |
| 插件 `mount` 期间 | 插件 `provide` 自己的服务 |
| 插件需要在退出时收尾 | 在插件自己的 `Drop` 里 `revoke` |
| 壳销毁 | 服务表整体丢弃 |

**顺序敏感的只有一件事**：A 的 `mount` 里要 `require` B 的服务，B 必须先 `mount`。这由宿主的装配顺序决定，壳不做依赖拓扑排序——显式顺序比隐式排序容易排查。插件间的强依赖本身就是设计信号：两者该合并，或该抽出一个更底层的提供方。

### 9.5 事件总线：一对多通报

中介者解决"我要一个能力，取来调"；它解决不了"这件事发生了，谁在意谁处理"——两个插件互相持有句柄，就成了硬依赖。

`Events` 是随 `App::new` 一起登记的服务。**事件只有一种形态：名字 + 具名参数**。框架自己不生产事件，也不按类型分派、不为每个事件定义类型：名字由发布方自己定，参数是「参数名 → 值」，和 Redis 投递消息同一形态，接收方按参数名取。

```rust
// 发布方：只说这里发生了什么、带什么参数
app.events().emit(Event::new("file_opened").with("path", PathBuf::from(path)), cx);

// 接收方：按名字订阅，按参数名取值
let sub = app.events().on("file_opened", |event, cx| {
    let Some(path) = event.arg::<PathBuf>("path") else { return };
    // 用 cx 改实体、触发重绘
});
```

**命名**：只说发生了什么，不写接收方（`file_opened`，不是 `open_in_explorer`）；框架不规定格式，也不要求任何前缀。也不按文件类型拆成一族事件，文件类型由接收方按扩展名自己判。名字是字符串契约，拼错在运行期不报错，靠发布方自查；两个插件真撞了名，后到的改自己的那个。

四条约束：

1. **按名字分派**：订阅与发布用同一个名字对齐，订阅方只收到自己报过名的那些事件；`ANY`（`"*"`）是观察者订阅，全收且永远最后收到，只给监控台、日志面板用。参数值是 `Rc<dyn Any>`，多个接收方用 `event.arg::<T>("名字")` 各自借出、字符串参数用 `event.str("名字")`，名字或类型不对就是 `None`；值取不到类型时退化成字符串也照样能用。
2. **同步、在发布方线程**：处理函数拿 `&mut App`，可以在里面 `entity.update(cx, ..)` 重绘，也可以再发事件（发布时先拷贝订阅者名单）。
3. **凭据即寿命**：`Subscription` 丢掉就退订。所以订阅必须挂在**寿命等于壳**的对象上——服务（`ServiceContext` 里的 `Rc`）或视图实体。挂不住就会静默失效：插件实例在壳创建时被丢弃，插件字段里的订阅跟着一起没。这是踩过的坑，不是推测。
4. **可能无人接收**：没有订阅者时事件被丢掉，返回 0；名字拼错也只是没人接，不是错误，开发期用 `has_subscribers(name)` 自查。要"迟到的订阅也能收到"就得自己留待办（例：Explorer 把待打开的文件先存一份，视图建好后取走）。

。

---

## 十、插件层

### 10.1 三方法生命周期

```rust
pub trait Plugin {
    /// 纯注册：只填条目，不建立运行时资源，不做 I/O。
    fn declare(&self, app: &mut App) -> Result<(), StartupError> { Ok(()) }

    /// 建立运行时资源：Entity、订阅、任务。
    fn mount(&self, app: &mut App, cx: &mut gpui::App) -> Result<(), PluginError> { Ok(()) }
}
```

**为什么拆 declare 与 mount**

`declare` 是声明式装配的一部分，参与启动期校验——必须在开窗前跑完，且不能有副作用。`mount` 可以建实体、订阅、拉任务，甚至失败。两者分开，校验才能在“什么都没发生”的状态下完成。

**为什么 mount 收 `cx` 而不是壳的作用域对象**

建实体、订阅、拉任务在 GPUI 里全都要应用上下文；壳再包一层作用域，等于把 GPUI 已有的能力重新命名一遍。资源的归属在 Rust 里本来就是确定的：插件把订阅与任务存在自己的结构体里（或交给它创建的实体持有），结构体 drop，订阅自动断开、任务自动取消——不需要壳代管。

**没有 unmount**

编译期链接的插件与应用同寿命，唯一需要收尾的时刻是进程退出，而那时不需要谁去“干净地断开订阅”。真要写盘、要向外注销的场景，由插件自己在 `Drop` 里做——这是它自己的资源，它的类型知道怎么收尾。

### 10.3 失败分层

| 失败点 | 处置 | 用户看到 |
|---|---|---|
| 宿主 `initialize` 失败 | 整体不启动 | 明确的错误报告，不出现窗口 |
| 启动期校验失败 | 整体不启动 | 指出哪条契约不成立（如“行 inbox 找不到内容条目”） |
| 单插件 `mount` 失败 | 该插件降级：不装入它的条目 | 界面可用，缺这个插件的功能 |
| 运行期服务缺失 | 调用方得到 `ServiceError` | 由调用方决定提示，壳不代劳 |

**降级而不是全崩**：一个插件失败不该让应用不可用。但降级必须干净——撤销条目、销毁实体、注销服务，三件事一个不能少，否则界面会留下一个点了没反应的入口，比缺功能更糟。

---

## 十一、装配与卸载时序

### 11.1 装配

```
1. hullo::run(entry)
2. 建 Shell（ShellState 初始值 + 八面空注册表）
3. ServiceContext::provide(dyn ShellHost ← 壳弱引用)
4. entry.initialize(&mut app)
      ├─ 宿主注册条目
      └─ 宿主 provide 自己的服务
5. 按声明顺序逐插件 declare(app)
6. 按声明顺序逐插件 mount(app, cx)
7. Shell::validate()
      ├─ 通过 → open_window
      └─ 失败 → StartupError，进程退出，不开窗
8. 首次布局：三栏宽度、活动条目、Detail 初态
9. 首帧渲染
```

### 11.2 卸载

```
1. 关窗
2. 壳销毁 → host_slot 清空（视图不再能拿到意图服务）
3. 服务表整体丢弃
4. 视图实体、订阅、任务随之 drop
```

**为什么没有“逐插件卸载”**：插件在编译期链接进二进制，与应用同寿命；没有热插拔，就没有“卸载某个插件”这件事。随进程退出的是整个应用，顺序由类型所有权决定，不需要壳编排。

真要支持运行期卸载，先要解决的问题不是卸载顺序，而是“插件提供的服务还有谁在用”——那需要一代新的设计，不在这里假装已经有了。

---

# 第三部分 · 总：回到整体

## 十二、契约清单

### 12.1 必须成立

1. 三栏是壳的固有结构，插件无法改变骨架，只能填内容。
2. Sidebar 只接受行数据；例外是整节自定义，且仅在该节 `rows` 为空时生效。Content / Detail / Toolbar / Overlay / Sheet / Floater 六面只接受视图工厂；Settings 接受页与行的复合数据。
3. 八个面各有独立注册表，不共用、不互操作。
4. 区内 id 唯一；排序按面固定（Sidebar 按数组序、Sheet 按栈序、其余按 `order`）；注册表对外只读；跨面归属在启动期校验。
5. `active_content`、`displayed_detail`、`detail_pool`、四个折叠位、三栏宽度，只有壳能写。
6. Detail 同一时刻只显示一个条目；`close` 回池与 `collapse` 收轨道是两件事，不得合并。
7. 池有容量上限并按 LRU 淘汰；淘汰走完整卸载路径。
8. 壳的意图能力经 `ShellHost` 提供，`App` 上不挂意图方法；句柄为弱引用，壳已销毁时返回可预期错误。
9. 业务决策外置：壳不猜“什么时候该打开 Detail”，只保证“界面不会什么都不剩”。
10. 服务桥以类型为 key，重复提供与缺失取用都是显式错误；提供方卸载必须注销。
11. 插件 = `declare` + `mount`，两者都可省略；插件自建资源由它自己的类型持有与回收。
12. 装配完成后才开窗，开窗前完成全部校验。
13. 零业务词汇、零文案壳：公开 API 无业务概念，骨架无任何文案。
14. 视图区几何归壳：宽度、让位、内边距由壳算，视图不自算布局边界。
15. 控件来自 GPUI Kit；壳私有原语仅五类，且只用主题 token。

### 12.2 明确不做

树状任务派发与编排、插件间直接引用、消息总线、布局自定义、主题定制器、多窗口容器、插件动态加载、容器内 popover、浮窗跨会话持久化。

## 十三、模块结构与依赖

```
hullo/
├── src/
│   ├── lib.rs            对外导出：prelude、run、App、AppEntry、Plugin
│   ├── entry.rs          AppEntry 与启动流程
│   ├── shell/
│   │   ├── mod.rs        壳的装配与状态机
│   │   ├── state.rs      ShellState 与意图处理
│   │   ├── layout.rs     三栏几何、折叠、拖拽仲裁
│   │   ├── host.rs       ShellHost 实现（弱引用）
│   │   └── input.rs      键盘、焦点、快捷键归属
│   ├── surfaces/
│   │   ├── sidebar.rs    分节、行、头尾席位
│   │   ├── content.rs    活动条目与回退
│   │   ├── detail.rs     轨道、池、宽度仲裁、按钮组
│   │   ├── toolbar.rs    两席位与归属
│   │   ├── overlay.rs    modal / banner
│   │   ├── sheet.rs      抽层栈
│   │   ├── floater.rs    浮窗
│   │   └── settings.rs   页与行
│   ├── primitives/       五类壳私有原语（只用主题 token）
│   ├── mediator.rs       服务表
│   ├── plugin.rs         AppEntry、Plugin
│   ├── validate.rs       启动期校验
│   └── error.rs          StartupError、ShellError、ServiceError、PluginError
└── themes/
    └── hullo.json         亮暗两套主题（键映射见 DESIGN-UI.md）
```

`themes/` 放在包目录内而不是仓库根：主题以 `include_str!` 编进二进制，cargo 打包只收包目录内的文件，放在仓库根会导致发布出来的 crate 编译失败。

依赖方向：`lib` → `entry` → `shell` → `surfaces` → `primitives`。`mediator` 与 `plugin` 被 `shell`、`entry` 使用，不反向依赖任何面。`primitives` 之下不再有 hullo 自己的模块——它直接使用 GPUI 与 GPUI Kit。

## 十四、扩展点表

要加东西时先查这张表，不要临时发明机制。

| 需求 | 往哪里加 | 不要做什么 |
|---|---|---|
| 增加一个导航入口 | Sidebar 加一行，同时 Content 加对应条目 | 往侧栏塞按钮组件 |
| 增加一个主工作面 | Content 加条目（id 与行对应） | 改三栏结构 |
| 增加一个详情视图 | Detail 加条目，声明 `owner` 与宽度模式 | 自己开一个右侧容器 |
| 增加应用级工具入口 | Toolbar 加无 `owner` 条目 | 塞进侧栏 footer 假装是工具 |
| 增加当前工作面专属动作 | Toolbar 加带 `owner` 条目 | 改 Content 视图内部布局去放按钮 |
| 弹一个确认框 | Overlay 加 modal（互斥，至多一个） | 自己画遮罩 |
| 进入一个完整工作面 | Sheet 加条目 | 用 modal 塞大内容 |
| 开一个临时参照窗口 | Floater | 开真正的第二个窗口 |
| 增加一组设置 | Settings 加页与行 | 自己做一个设置窗口 |
| 两个插件要协作 | 一方 `provide` 类型化服务，另一方 `require` | 直接 import 对方类型 |
| 需要在后台持续跑 | 把 `Task` 存在插件自己的结构体里 | 裸 `spawn` 后句柄随手丢掉（任务会被取消，且无人知道） |
| 需要新的窗口级能力 | 宿主侧自行实现 | 期望壳代为提供 |

## 十五、术语表

| 术语 | 含义 |
|---|---|
| 壳（Shell） | 承载三栏母版、八面注册表与编排状态的单一持有者 |
| 面（Surface） | 一个可注册的界面区域，共八个 |
| 条目（Entry） | 注册到一个面上的单元，带 id 与可选 order |
| 活动条目 | Content 当前显示的唯一条目 |
| 显示位 | Detail 当前唯一显示的条目所占的位置 |
| 池（Pool） | Detail 条目被关闭后停留的位置，有上限、LRU 淘汰 |
| 轨道（Rail） | Detail 这一栏本身，可收起与展开 |
| 归属（owner） | 一条条目属于某个 Content 条目，用于按钮组与候选绑定 |
| 中介者（Mediator） | 服务表的持有者，按类型转发能力 |
| 服务契约 | 用 trait 表达的能力接口，消费方只依赖它 |
| 意图（Intent） | 请求壳做某个状态变更，可能失败 |
| 状态（State） | 壳持有的编排事实，唯一写入口在壳内 |
| 池（Pool） | 详情关闭后视图上下文的暂存处，按容量上限与 LRU 淘汰 |

## 十六、参考资料

用于查证 GPUI 与 GPUI Kit 的能力边界与用法，不属于本设计的组成部分：

- GPUI：https://github.com/zed-industries/gpui
- GPUI Kit：https://github.com/longbridge/gpui-kit
- GPUI Kit 文档：https://gpui-kit.com/versions/main/docs/
- 主题机制：https://gpui-kit.com/component/theme/
- 几何与颜色语义：https://gpui-kit.com/docs/geometry/
