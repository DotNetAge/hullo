# hullo

[English](README.md) | 简体中文

基于 [GPUI](https://gpui.rs) 的插件化桌面 UI 框架。引入即得一套标准三栏界面，功能以插件装配的方式填进去。

```rust
app.sidebar().row(Row::nav("inbox", "收件箱").icon(IconName::Inbox));
app.content().entry(ContentEntry::new("inbox", View::new(|_, cx| cx.new(|_| InboxView).into())));
```

没有布局代码，没有自己画的侧栏，也没有"先抄一个模板再改"的中间态。侧栏、内容、详情、工具栏、抽屉、设置页都由框架提供，插件只声明"哪一节、哪一行、哪一条内容、挂在什么位置"。

## 它解决什么

桌面客户端的骨架几乎都一样：左边一列导航，中间一块主工作面，右边一块详情。每一代新应用都要重写一遍，每次都重写得比上次差一点——折叠、拖宽、占满、关掉再开、亮暗主题，这些细节没有尽头。

hullo 把这些做成母版：**三栏是一份固定结构，不是可选项**。侧栏与内容栏永不关闭，详情是唯一可关的栏。你要写的只有业务视图与它们的声明。

## 特性

- **三栏母版开箱即用**：侧栏可折叠成图标轨、可拖宽；内容栏是主工作面；详情可拖宽、可占满整个内容区、可关闭回池。
- **不重复造组件**：侧栏、工具栏这些面直接落在 [gpui-kit](https://gpui-kit.com) 的成熟组件上——分节、节头折叠、条目悬停态、收起后的图标轨都是组件给的，hullo 只补声明与状态编排；组件与本框架的口径不一致时打最小补丁，不另画一套。
- **零预制插件**：壳内不含任何业务条目。一个空项目启动后就是一份干净的三栏骨架。
- **声明式装配**：插件在 `declare` 里往注册表写条目，不接触布局，也不接触编排状态。
- **中介者模式**：界面状态的改变由 `ShellHost` 这唯一一条通道发出，视图不持有编排权，耦合只有一处。
- **详情即显示位加池**：关闭不是销毁，条目进池；再次打开从池里取出，视图上下文仍在。
- **五个覆盖面**：工具栏（可按内容区/详情区分栏挂载）、抽屉（可叠多层）、浮层、浮窗、设置页。
- **一套主题两档明暗**：亮色与暗色共用同一套颜色令牌，界面各处只读令牌、不写色值。
- **一条命令起项目**：`hullo init` 把 Cargo 清单、nightly 工具链、启动程序、`AGENTS.md` 和随项目下发的开发技能一次立好。
- **技能随项目走**：项目里自带 `.agents/skills/`，人和 AI 接手时先读技能再写代码，不靠翻手册。
- **原生窗口质感**：macOS 毛玻璃背景、交通灯位置、隐藏系统标题栏，视觉与系统一致。

## 快速开始

先装脚手架，再生成项目——Cargo 清单、nightly 工具链、启动程序、`AGENTS.md`，以及 `.agents/skills/` 下的 `hullo-*` 开发技能：

```bash
brew tap DotNetAge/hullo
brew install hullo
hullo init my-app
cd my-app && cargo run
```

Homebrew tap 是首选，`brew upgrade hullo` 就是升级；tap 只有一份 formula，由发布产物自动同步，不手写版本号。没有 Homebrew 的机器用安装脚本：

```bash
curl -fsSL https://raw.githubusercontent.com/DotNetAge/hullo/main/crates/hullo-cli/install.sh | sh
```

脚本按平台取包（macOS arm64/x86_64、Linux x86_64/aarch64）并校验校验和。想自己编：`cargo install --path crates/hullo-cli` 或 `cargo install --git https://github.com/DotNetAge/hullo hullo-cli`——CLI 只依赖 std，既不需要 nightly，也不需要 macOS。

`hullo init <目录名>` 生成的骨架已能编译；`--hullo path:/abs/path/to/hullo/crates/hullo` 把依赖指到本地检出而不用 git 分支，`--force` 才覆盖已存在文件（缺省一律跳过）。`hullo agents <目录名>` 只重放技能，用于升级依赖后的存量项目。

hullo 未发布到 crates.io，生成的清单依赖仓库地址，因此首次构建需要联网从 git 取，并且要 nightly 工具链，见下文「工具链与平台」。

一个最小可运行的应用，60 行以内：

```rust
use hullo::gpui_kit::assets::{AllAssets, IconName};
use hullo::gpui_kit::component::{h_flex, v_flex};
use hullo::gpui_kit::*;
use hullo::surfaces::{ContentEntry, DetailEntry, Row, Section};
use hullo::{App, AppEntry, Plugin, StartupError, View, run_with_assets};

struct InboxView;

impl Render for InboxView {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        v_flex().size_full().p_4().gap_2().child("收件箱内容区")
    }
}

struct MailDetail;

impl Render for MailDetail {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        h_flex().size_full().p_6().child("详情栏")
    }
}

struct Mail;

impl Plugin for Mail {
    fn declare(&self, app: &mut App) -> Result<(), StartupError> {
        app.sidebar()
            .title("邮件")
            .subtitle("0.1")
            .section(Section::new("work").title("工作区"))
            .row(Row::nav("inbox", "收件箱").icon(IconName::Inbox));

        app.content().entry(
            ContentEntry::new("inbox", View::new(|_, cx| cx.new(|_| InboxView).into()))
                .title("收件箱"),
        );

        app.detail().entry(DetailEntry::new(
            "inbox",
            "邮件详情",
            View::new(|_, cx| cx.new(|_| MailDetail).into()),
        ));

        Ok(())
    }
}

struct Workspace;

impl AppEntry for Workspace {
    fn initialize(&mut self, app: &mut App) -> Result<(), StartupError> {
        app.install(Mail);
        Ok(())
    }
}

fn main() {
    if let Err(err) = run_with_assets(Workspace, AllAssets) {
        eprintln!("启动失败: {err}");
    }
}
```

`run_with_assets` 的第二个参数是图标集：用 `IconName` 提供的图标时传 `AllAssets`（整套 lucide），只要少量图标可以改用默认集。

完整示例在 [`examples/hello`](examples/hello)：一个邮件客户端，含侧栏分组与角标、详情工具栏、抽屉表单。

## 用技能开发

`hullo init` 会在项目里放一个 `.agents/skills/`，六份技能按「什么时候需要读」切开，不按模块切：

| 技能 | 什么时候读 |
|---|---|
| `hullo-shell-integration` | 新建宿主、装插件、`ShellHost` 怎么调、启动报错怎么修。这是总纲，也是「组件库有的先查组件库」这条纪律的出处 |
| `hullo-sidebar` | 加侧栏行与分组、节头折叠、收起成图标轨，或宿主自己用 `Sidebar` 组件画整栏 |
| `hullo-content-detail` | 注册内容条目、切活动条目、详情宽度档、关闭回池后再次打开 |
| `hullo-overlays-and-prefs` | 抽屉、浮层、浮窗、设置页与设置行 |
| `hullo-plugin-authoring` | 从零写一个插件：选面、写 `declare`、建视图、装配自测 |
| `hullo-agent-debug` | 用 gpui-agent 调试真实窗口、给插件补控制面节点与调用、给内置助手接 UI 操作 |

生成的 `AGENTS.md` 第一条军规就是「写 hullo 应用代码或插件，必须先读 `.agents/skills/` 里对应技能再动手」，下面跟一张任务到技能的对照表。升级依赖后 `hullo agents <目录名>` 只重放技能，不动业务代码。

技能不是给文档加一层壳。写的是「这一面能声明什么、写错了会看到什么现象、当前实现里哪几处和文档口径还不一致」——最后那条只有读源码才写得出来。源码仓库里它们在 [`skills/`](skills)，跟着框架一起版本化。

## 三栏与插件模型

宿主只实现 `AppEntry::initialize`，界面骨架完全由框架给出；业务以 `Plugin` 的形式装进去。

```rust
pub trait AppEntry {
    fn initialize(&mut self, app: &mut App) -> Result<(), StartupError>;
}

pub trait Plugin {
    fn declare(&self, app: &mut App) -> Result<(), StartupError> { Ok(()) }        // 写声明
    fn mount(&self, app: &mut App, cx: &mut App) -> Result<(), PluginError> { Ok(()) } // 需要运行时能力时
}
```

三栏的职责是固定的：

| 栏 | 职责 | 可关闭 |
|---|---|---|
| Sidebar | 导航。可折叠成图标轨，可拖宽 | 否 |
| Content | 主工作面。同一时刻一个活动条目 | 否 |
| Detail | 旁侧详情。可拖宽、可占满内容区、可关闭回池 | 是 |

侧栏整栏由 gpui-kit 的 `Sidebar` 组件渲染，不是本框架自绘：分节、节头折叠、条目悬停态、徽标、收起后的图标轨都由组件实现，hullo 侧只维护声明与展开/收起状态。收起宽度用 `ui::RAIL_WIDTH` 经 `collapsed_width` 传进去，收起动画也在组件里，不另写一套。

详情支持四档宽度声明，显示哪个条目就用哪个条目的声明宽，切换时不会乱跳：

| 声明 | 用途 |
|---|---|
| `WidthMode::Default` | 用框架缺省宽度 |
| `WidthMode::Preferred(px)` | 文档预览、图片等中等宽度 |
| `WidthMode::MatchContent` | 占满整个内容区，适合长文、对照阅读 |
| `WidthMode::OpenMax` | 取宽度上限，用户仍可拖窄 |

需要改变界面状态时，插件调用 `ShellHost`：

```rust
host.open_detail(id, cx)?;     // 打开某条详情
host.expand_detail(cx)?;       // 占满内容区
host.collapse_detail(cx)?;     // 回到常规宽度
host.close_detail(cx)?;        // 关闭，条目回池
host.activate_content(id, cx)?; // 切换内容栏条目
host.toggle_sidebar_compact(cx)?; // 折叠或展开侧栏
```

这一层是框架里唯一的中介：视图不直接改布局，跨模块协作也不互相持有引用。插件之间共享对象走服务注册表（按类型取用，`provide` / `require`）。

## 事件总线

服务注册表解决「我要一个能力，取来调」；事件总线解决另一半：「这件事发生了，谁在意谁处理」。发布方不知道谁在听，多一个关心者只多一个订阅，发布代码一个字都不用改。

事件只是一个名字加若干具名参数，不是每个事件一个类型。发布方说清这里发生了什么、带上接收方需要的参数，和发一条 Redis 消息一样：名字是名字，参数是「参数名 → 值」，谁在意谁按名字订阅。插件之间不必共享类型，也不必继承什么。

```rust
// 发布方：只说发生了什么、带什么参数
app.events().emit(Event::new("file_opened").with("path", path), cx);   // 同步分派，返回处理者个数

// 接收方：按名字订阅，按参数名取值
let sub = app.events().on("file_opened", |event, cx| {
    let Some(path) = event.arg::<PathBuf>("path") else { return };
    // 处理函数拿 &mut gpui::App：可以 entity.update(cx, ..) 重绘，也可以再发事件
});
```

名字只写发生了什么，不写谁来处理：`file_opened` 可以，`open_in_explorer` 不行——后者把接收方写进了契约。框架不规定名字格式，也不必给名字加任何前缀：发布方给自己的事情起个名字就够了。

四条规矩：

- **按名字分派**：订阅方只收到自己报过名的那些事件。`ANY`（`"*"`）是观察者订阅，全收、永远最后收到，只给监控台与日志面板这类地方用。参数是「参数名 → `Rc<dyn Any>`」，接收方用 `event.arg::<T>("名字")` 借出，字符串参数直接用 `event.str("名字")`；名字或类型不对就是 `None`。
- **同步、可重入**：发布时先拷贝订阅者名单再逐个调用，处理函数里再发布、再订阅都不会撞借用。
- **凭据即寿命**：`Subscription` 丢掉就退订，所以订阅必须挂在寿命等于壳的对象上——常驻订阅登记成服务，视图级订阅放进视图实体字段。挂在插件结构体字段里会静默失效：插件实例在壳创建时被丢弃，`emit` 此后恒返 0，且没有任何报错。
- **可能无人接收**：没有订阅者时事件被丢掉（返回 0，不是错误）。名字拼错在运行期不报错，开发期用 `has_subscribers(name)` 自查即可。要「迟到的订阅也能收到」，接收方自己留待办槽，总线不缓存。

诊断用 `subscriber_count(name)` / `has_subscribers(name)`，发布方也可以据此决定要不要准备事件体。

## 覆盖面

除三栏外，框架还提供四个可按需使用的界面层次：

- **Toolbar**：挂在栏头右侧，可按内容区或详情分别挂载，由壳与插件按钮共同组成。
- **Sheet**：从内容区滑出的抽屉，可叠多层，带标题条与可选底栏动作条。
- **Overlay**：整窗浮层，用于登录、向导这类需要独占交互的流程。
- **Floater**：跟随锚点的浮出面板，用于上下文菜单、快捷键提示。
- **Settings**：设置页，独立于三栏，由插件登记分区。

## 工具链与平台

- **必须 nightly**：`gpui-macros` 使用了 nightly 特性，stable 工具链编译不过。仓库里的 `rust-toolchain.toml` 已固定版本，`rustup` 会自动切换。
- **平台**：目前面向 macOS 开发与验证（窗口毛玻璃、交通灯位置按 macOS 调校）。GPUI 本身支持 Linux 与 Windows，但本框架尚未在那些平台上验证。
- **状态**：0.1，API 仍可能调整。设计文档与实现同步维护，接口变更会在文档里写清。

## 文档

- [`DESIGN.md`](DESIGN.md)：总体设计。母版结构、装配入口、编排状态、插件生命周期。
- [`DESIGN-SURFACES.md`](DESIGN-SURFACES.md)：八个界面面的契约。每一面能声明什么、行为边界、实现写法。
- [`DESIGN-UI.md`](DESIGN-UI.md)：视觉规范。几何、字号、间距、色彩、明暗两档的取值。
- [`DESIGN-CLI.md`](DESIGN-CLI.md)：脚手架设计。命令面、生成树、发布与安装（Homebrew tap 与安装脚本）、非目标。
- [`skills/`](skills)：随项目下发的六份开发技能。
- [`TODO.md`](TODO.md)：尚未完成与尚未验证的部分。

## 许可

MIT，全文见 [LICENSE](LICENSE)。
