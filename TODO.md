# TODO

## 壳

- 详情条目的声明宽没有进仲裁：`DetailEntry::width_mode`（示例里是 `Preferred(360)`）目前不参与 `slots()` 的计算，宽度只取 `Layout` 的两档（占满 / 缺省 320）。验收：声明 360 的详情打开时就是 360，声明 `OpenMax` 的取 70% 上限，切换条目时宽度跟着变。
- Sheet 没有运行期入口：现在只能装配期 `app.sheet().push(..)`（示例靠 `HULL_DEMO_SHEET` 开关触发验证）。插件在运行期想开一层抽层（“写邮件”这类动作），需要一条宿主方法 + 注册表区分“定义”与“压栈”。验收：点侧栏“写邮件”行能弹出抽屉，关掉能再开。
- `content_views` / `detail_views` 缓存与池对齐：视图实体当前只增不减，`DetailDeck` 的容量上限没有落到实体上。验收：连续打开 20 个不同详情后，被淘汰条目的实体确实释放。
- 分隔条与窗口拖动带的关系未验证：内容头承担拖动带时，紧贴的分隔条不能抢走拖动。验收：拖头部移动窗口，拖分隔条改宽度，两者不互相干扰。

## 验证

- 真实鼠标链路未验证（本机 CGEvent 注入无辅助功能权限，返回 nil）：点侧栏行是否联动内容与详情、详情关闭是否回池、占满/恢复按钮来回切、Sheet 关闭钮、折叠钮来回切两次栏宽是否正确复原、rail 态鼠标移入标题格时标题是否真的换成展开钮。已用“启动即折叠”“启动即不打开详情”“钉死 `detail_expanded`”“`HULL_DEMO_SHEET=1` 启动即压抽屉”“强制 `rail_hover=true`”几种临时变体验证过静态形态。验收：手工移一遍鼠标并把现象记进 `.agents/notes`。
- 毛玻璃观感未取得视觉证据：整窗 `Blurred` + 侧栏 0.72 半透明已按设计落地，但窗口背后没有内容时看不出差别（背后是纯色桌面）。验收：把 hullo 叠在一个有内容的窗口上截图，确认侧栏透出模糊色。
- 主题是否真正生效未做视觉确认：换 `light_theme` 后色值是否用上 hullo 主题，亮暗切换是否即时。验收：切一次暗色，截图对比。
- 窄窗口下的三槽分配未测：窗口拉窄到 900 以下时，侧栏 + 内容 + 详情的最小宽之和可能超出容器，`flex_none` 的槽不会自己缩。验收：把窗口拉到 800 宽截图，确认没有溢出裁切。

## 文档

- 声明式侧栏缺键盘导航与无障碍角色：行只有点击路径，没有单焦点位、上下键跨节移动、`Role::TreeItem` / `aria-selected`。整栏 `sidebar_kit` 路径这些全有。验收：声明式路径能用上下键走完全部行，Enter 触发，无障碍树里每行是一个 tree item。
- `skills/` 目录下的四份技能是注册副本的源：改完要 `mindx skill add ./skills/<name>` 重装，注册表装在 `~/.mindx/skills/<name>`，不会自动跟踪仓库改动。

- `DESIGN-SURFACES.md` 八面签名需按实现逐节复核一遍：Sidebar / Toolbar / Detail / Sheet 已对齐，Overlay / Banner / Floater / Settings 尚未逐条比对。
- 文档写了但代码没有（写技能时逐条 grep 确认，均需要么补实现、要么从文档删除）：
  - `Row::on_click` 全仓无调用点，`RowKind::Action` 点击后直接 `return`：动作行点了没反应。验收：点的动作行能触发宿主回调，或文档明确「动作行不可用，改用整栏 Sidebar」。
  - `DetailEntry::flush` 无任何读取点，壳本来也不给内容/详情体加内边距：该字段是空转。验收：删字段或真正落地「默认加内边距 + flush 关闭」。
  - `SidebarRegistry` 没有 `append`（`DESIGN-SURFACES.md` 3.3 写了运行期增行）；运行期加行无公开入口。验收：补方法或改文档。
  - toolbar 的 `owned_by` 语义分裂：`visible_in` 按该栏当前条目比对，`validate` 一律查 detail 表，导致内容栏头的归属式工具写 owner 必失败。验收：按 surface 分表校验。
  - `ContentPanel` 空态写死文案「没有可显示的内容」，违反零文案壳。验收：空态无字，宿主注册兜底条目。
  - `OverlayRegistry::modal` 的互斥只有 `debug_assert`，release 不拦、validate 不查。验收：启动期校验拦截第二个模态。


## CLI

- `hullo init` 生成的项目只验到 `cargo check` 通过，未实机跑起窗口。验收：`cd` 进生成目录 `cargo run`，确认三栏壳正常出现、点「首页」有内容。
- 生成物依赖 git 分支（`branch = "main"`），未固定 tag/rev：分支历史被改写时下游构建会静默换代码。验收：发版时给 `hullo init --hullo git` 加可选 `rev`，或等 crates.io 首发后改回语义版本。
- `crates/hullo-cli/build.rs` 把 `skills/` 编进二进制：技能缺失时构建仍通过，靠 `init`/`agents` 启动时的空清单检查兜住（已实现，会直接报错退出）。
- CLI 未纳入 CI/`cargo test`：目前只有手工跑过的生成 + check。验收：加一个用 `tempfile` 的集成测试，断言生成树与幂等跳过。
- CI 工作流未在真实 Actions 上跑过：`ubuntu-24.04-arm` 的 arm 公开 runner、musl 链接、`gh release upload` 权限都只是按文档配置。验收：推一个 `hullo-cli-v*` 标签，四个产物齐、`install.sh` 能从真发布装上。
- `vendor/` 未入版本库：干净克隆后 `cargo build` / `cargo check` 直接失败（根 `[patch.crates-io]` 指向不存在的路径）。验收：提交 `vendor/gpui-component`，或把补丁改成不依赖本地路径的形式。
- `skills/` 未入版本库：`cargo install --git` 装出的 CLI 没有技能（现已直接报错退出，但仍需提交 `skills/`）。验收：干净克隆里 `cargo install --path crates/hullo-cli` 后再 `hullo init`，`.agents/skills` 五份齐。
- `--force` 的破坏面未限制：它会覆盖目标目录里同名的 `Cargo.toml`、`src/main.rs`，误用一次就丢改动。验收：改成只覆盖本工具生成过的文件，或写入前要求目标目录为空。
- Homebrew 通道只差一次发布：tap 仓库 `DotNetAge/homebrew-hullo` 已建，`sync.yml` 与 `cli.yml` 的 formula 渲染已就位，但仓库里没有任何 `hullo-cli-v*` 发布，tap 里因此没有 `Formula/hullo.rb`，`brew install hullo` 报找不到。验收：推一个 `hullo-cli-v*` 标签，等 release 出 `hullo.rb`，手动跑一次 tap 的 sync，再看 `brew install hullo` 装上并能 `hullo init`。
- tap 的 `sync.yml` 未在真实 Actions 上跑过（定时触发是每天 03:00 UTC）：`gh release list/download` 的权限与 `git push` 的 bot 提交都只是按文档配置。验收：首个发布后手动 `workflow_dispatch` 一次，确认 `Formula/hullo.rb` 落库、版本号与 `SHA256SUMS` 一致。
- formula 的 arm 分支未经实装验证：本机是 Intel，只走过 `on_intel`；`on_arm` 的 url 拼写与 sha256 只能等 Apple Silicon 机器或 Linux arm runner 上 `brew install` 验收。
- `packaging/homebrew-hullo/` 是 tap 仓库的镜像：两处内容靠人同步。验收：要么删掉镜像改为只在 tap 仓库改，要么在 tap 仓库加 CI 反向校验；当前只有 README 一句话提醒。
