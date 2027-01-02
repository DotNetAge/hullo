# hullo

English | [简体中文](README.zh-CN.md)

A plugin-based desktop UI framework built on [GPUI](https://gpui.rs). Include it and you get a standard three-pane layout out of the box; everything else is assembled from plugins.

```rust
app.sidebar().row(Row::nav("inbox", "Inbox").icon(IconName::Inbox));
app.content().entry(ContentEntry::new("inbox", View::new(|_, cx| cx.new(|_| InboxView).into())));
```

No layout code. No hand-drawn sidebar. No "start from a template and patch it" phase. The sidebar, content pane, detail pane, toolbar, sheet and settings page are all provided by the framework — a plugin only declares which section, which row, which entry exists, and where it hangs.

## The problem it solves

Desktop apps end up with the same skeleton: a navigation column on the left, a main work area in the middle, a detail pane on the right. Every new app rewrites it, and each rewrite is slightly worse than the last — collapse, resize, expand, close-and-reopen, light and dark themes. The details never end.

hullo makes that skeleton a master layout: **the three panes are a fixed structure, not an option**. The sidebar and content pane never close; the detail pane is the only one that can. What you write is your business views and the declarations that place them.

## Features

- **Three-pane shell, ready to use** — the sidebar collapses into an icon rail and resizes; the content pane is the main work area; the detail pane resizes, can take over the whole content area, and closes back into a pool.
- **No reinvented widgets** — the sidebar and toolbars sit on mature [gpui-kit](https://gpui-kit.com) components: sections, collapsible section headers, row hover states and the icon rail all come from the component library, and hullo only adds declarations and shell state. Where the component disagrees with this framework, it gets a minimal patch rather than a second hand-drawn copy.
- **Zero prebuilt plugins** — the framework ships no business entries. A fresh project starts as a clean skeleton.
- **Declarative assembly** — plugins write entries into registries from `declare`; they never touch layout or shell state.
- **One mediator** — every change to shell state goes through `ShellHost`. Views hold no orchestration power, so coupling lives in exactly one place.
- **Detail as a slot plus a pool** — closing does not destroy. The entry returns to a pool and comes back with its view context intact.
- **Five surfaces** — toolbar (mountable per content or detail pane), sheet (stackable), overlay, floater, settings page.
- **Two themes, one token set** — light and dark share the same color tokens; widgets read tokens and never hard-code colors.
- **One command to start a project** — `hullo init` writes the Cargo manifest, the nightly toolchain pin, the entry program, `AGENTS.md` and the bundled development skills in one go.
- **Skills ship with the project** — `.agents/skills/` comes along, so whoever picks the project up (person or model) reads the skills before writing code instead of hunting for a manual.
- **Native window feel** — macOS blurred background, traffic-light position, hidden system title bar.

## Quick start

Install the scaffolder, then generate a project — Cargo manifest, nightly toolchain pin, entry program, `AGENTS.md` and the `hullo-*` development skills under `.agents/skills/`:

```bash
brew tap DotNetAge/hullo
brew install hullo
hullo init my-app
cd my-app && cargo run
```

The Homebrew tap is the default route — `brew upgrade hullo` is the upgrade path, and the tap carries a single formula that is synced from release artifacts rather than hand-written. Without Homebrew, use the installer:

```bash
curl -fsSL https://raw.githubusercontent.com/DotNetAge/hullo/main/crates/hullo-cli/install.sh | sh
```

The installer picks the binary for your platform (macOS arm64/x86_64, Linux x86_64/aarch64) and verifies its checksum. Prefer building it yourself? `cargo install --path crates/hullo-cli` or `cargo install --git https://github.com/DotNetAge/hullo hullo-cli` — the CLI depends only on std, so it needs neither a nightly toolchain nor macOS.

`hullo init <dir>` writes a skeleton that already compiles; `--hullo path:/abs/path/to/hullo/crates/hullo` points the dependency at a local checkout instead of the git branch, and `--force` overwrites existing files (nothing is overwritten by default). `hullo agents <dir>` re-drops just the skills, for projects created before an upgrade.

hullo is not published on crates.io; the generated manifest depends on the repository, so the first build fetches it from git and needs nightly — see [Toolchain and platforms](#toolchain-and-platforms).

A complete, runnable app in under 60 lines:

```rust
use hullo::gpui_kit::assets::{AllAssets, IconName};
use hullo::gpui_kit::component::{h_flex, v_flex};
use hullo::gpui_kit::*;
use hullo::surfaces::{ContentEntry, DetailEntry, Row, Section};
use hullo::{App, AppEntry, Plugin, StartupError, View, run_with_assets};

struct InboxView;

impl Render for InboxView {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        v_flex().size_full().p_4().gap_2().child("Inbox content")
    }
}

struct MailDetail;

impl Render for MailDetail {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        h_flex().size_full().p_6().child("Detail pane")
    }
}

struct Mail;

impl Plugin for Mail {
    fn declare(&self, app: &mut App) -> Result<(), StartupError> {
        app.sidebar()
            .title("Mail")
            .subtitle("0.1")
            .section(Section::new("work").title("Workspace"))
            .row(Row::nav("inbox", "Inbox").icon(IconName::Inbox));

        app.content().entry(
            ContentEntry::new("inbox", View::new(|_, cx| cx.new(|_| InboxView).into()))
                .title("Inbox"),
        );

        app.detail().entry(DetailEntry::new(
            "inbox",
            "Message",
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
        eprintln!("failed to start: {err}");
    }
}
```

The second argument to `run_with_assets` is the icon set: pass `AllAssets` (the full lucide set) when using `IconName` icons, or the default set if you only need a handful.

A fuller example lives in [`examples/hello`](https://github.com/DotNetAge/hullo/tree/main/examples/hello): a mail client with sidebar groups and badges, detail toolbar actions, and a sheet-based compose form.

## Developing with the skills

`hullo init` drops a `.agents/skills/` into the project. The six skills are split by *when you need to read one*, not by module:

| Skill | When to read it |
|---|---|
| `hullo-shell-integration` | New host, installing plugins, how to call `ShellHost`, fixing a start-up error. The overview, and the source of the "check the component library first" rule |
| `hullo-sidebar` | Sidebar rows and groups, collapsible section headers, the icon rail, or drawing the whole pane with the `Sidebar` component |
| `hullo-content-detail` | Registering content entries, switching the active one, detail width modes, reopening from the pool |
| `hullo-overlays-and-prefs` | Sheets, overlays, floaters, settings page and rows |
| `hullo-plugin-authoring` | Writing a plugin from scratch: pick the surface, write `declare`, build the view, self-test the assembly |
| `hullo-agent-debug` | Driving a live window with gpui-agent, adding control-plane nodes and invokes to a plugin, wiring UI control for a built-in assistant |

The generated `AGENTS.md` opens with a hard rule — "any hullo application or plugin code starts by reading the matching skill under `.agents/skills/`" — followed by a task-to-skill table. After an upgrade, `hullo agents <dir>` re-drops just the skills and leaves business code alone.

The skills are not a wrapper around the docs. What they say is what the code says: what a surface can declare, what actually happens when you get it wrong, and which documented rules the current implementation does not yet honour — that last part only comes from reading the source. In this repository they live under [`skills/`](skills) and are versioned with the framework.

## Three panes and the plugin model

The host implements a single method, `AppEntry::initialize`; the shell provides the entire skeleton, and features plug in as `Plugin`s.

```rust
pub trait AppEntry {
    fn initialize(&mut self, app: &mut App) -> Result<(), StartupError>;
}

pub trait Plugin {
    fn declare(&self, app: &mut App) -> Result<(), StartupError> { Ok(()) }        // declarations
    fn mount(&self, app: &mut App, cx: &mut App) -> Result<(), PluginError> { Ok(()) } // runtime setup
}
```

Each pane has a fixed responsibility:

| Pane | Role | Closable |
|---|---|---|
| Sidebar | Navigation. Collapses to an icon rail; resizes | No |
| Content | Main work area. One active entry at a time | No |
| Detail | Side detail. Resizes, can take over the content area, closes into a pool | Yes |

The whole sidebar is rendered by gpui-kit's `Sidebar` component, not hand-drawn here: sections, collapsible headers, row hover states, badges and the collapsed icon rail all come from the component, and hullo only maintains declarations and the expanded/collapsed state. The rail width goes in through `collapsed_width(ui::RAIL_WIDTH)`, and the collapse animation is the component's as well.

The detail pane accepts four width declarations. The visible entry's declaration wins, so switching entries never makes the pane jump around:

| Declaration | Use |
|---|---|
| `WidthMode::Default` | Framework default width |
| `WidthMode::Preferred(px)` | Document previews, images, medium layouts |
| `WidthMode::MatchContent` | Take over the entire content area — long text, side-by-side reading |
| `WidthMode::OpenMax` | Widest allowed; the user can still drag it narrower |

To change shell state, a plugin calls `ShellHost`:

```rust
host.open_detail(id, cx)?;        // show a detail entry
host.expand_detail(cx)?;          // take over the content area
host.collapse_detail(cx)?;        // back to normal width
host.close_detail(cx)?;           // close; the entry returns to the pool
host.activate_content(id, cx)?;   // switch the content pane entry
host.toggle_sidebar_compact(cx)?; // collapse or expand the sidebar
```

This is the framework's only mediator: views never mutate layout directly, and modules never hold references to each other. Shared objects between plugins go through the service registry (looked up by type, `provide` / `require`).

## Events

The service registry answers "I need a capability, hand it to me". The event bus answers the other half: "this happened — whoever cares handles it". The publisher does not know who listens, one more interested plugin means one more subscription, and the publishing code does not change.

An event is a name plus named arguments — not a type per event. The publisher names what happened and passes whatever arguments the listeners need, much like a Redis message: the publisher supplies them, the subscriber reads them by name. Nothing has to be shared between plugin crates, nothing has to be inherited.

```rust
// publisher: names the fact, passes the arguments listeners need
app.events().emit(Event::new("file_opened").with("path", path), cx);   // synchronous, returns the number of handlers

// receiver: subscribes by name, pulls arguments out by name (and type)
let sub = app.events().on("file_opened", |event, cx| {
    let Some(path) = event.arg::<PathBuf>("path") else { return };
    // handlers get &mut gpui::App: call entity.update(cx, ..) to repaint, or emit further events
});
```

A name states what happened, never who handles it: `file_opened` is fine, `open_in_explorer` is not — the latter bakes the receiver into the contract. The framework imposes no naming scheme: the publisher names its own fact, plain words are enough.

Four rules:

- **Dispatch by name.** A subscriber receives exactly the names it asked for. `ANY` (`"*"`) is a watcher subscription: it receives everything, always last, and exists for monitors and log panels only. Arguments are `name → Rc<dyn Any>`; every receiver reads them with `event.arg::<T>("name")`, gets `event.str("name")` for plain strings, and a wrong name or type simply yields `None`.
- **Synchronous and re-entrant.** The subscriber list is copied before the handlers run, so emitting or subscribing from inside a handler never trips the borrow checker.
- **The subscription handle is the lifetime.** Dropping a `Subscription` unsubscribes. Keep it on something that lives as long as the shell — a resident subscription goes into a registered service, a view-level one into the view entity's field. Keeping it in a plugin struct field fails silently: the plugin instance is dropped when the shell is created, `emit` returns 0 from then on, and nothing reports an error.
- **Nobody may be listening.** With no subscribers the event is discarded (returns 0, not an error). A misspelled name costs nothing at run time, so check it while developing with `has_subscribers(name)`. If late subscribers must still see an event, the receiver keeps its own pending slot — the bus does not buffer.

Use `subscriber_count(name)` / `has_subscribers(name)` for diagnostics, or when the publisher only wants to build an event somebody will read.

## Surfaces

Beyond the three panes, the framework provides four optional layers plus a settings page:

- **Toolbar** — mounted at the right end of a pane header, per content or detail pane, combining shell buttons with plugin buttons.
- **Sheet** — a drawer sliding over the content area, stackable, with a title bar and an optional footer action bar.
- **Overlay** — a window-level layer for flows that need exclusive interaction, such as sign-in or wizards.
- **Floater** — an anchored floating panel for context menus and shortcut hints.
- **Settings** — a page independent of the three panes; plugins register sections into it.

## Toolchain and platforms

- **Nightly required.** `gpui-macros` uses a nightly feature and does not compile on stable. The repository's `rust-toolchain.toml` pins the version and `rustup` switches automatically.
- **Platforms.** Developed and verified on macOS (blurred window background and traffic-light placement are tuned for it). GPUI itself supports Linux and Windows, but this framework has not been verified there.
- **Status.** 0.1 — APIs may still change. The design documents are maintained alongside the implementation, and interface changes are documented.

## Documentation

- [`DESIGN.md`](https://github.com/DotNetAge/hullo/blob/main/DESIGN.md) — overall design: master layout, assembly entry points, shell state, plugin lifecycle.
- [`DESIGN-SURFACES.md`](https://github.com/DotNetAge/hullo/blob/main/DESIGN-SURFACES.md) — contracts for all eight surfaces: what each can declare, behavioral boundaries, implementation notes.
- [`DESIGN-UI.md`](https://github.com/DotNetAge/hullo/blob/main/DESIGN-UI.md) — visual specification: geometry, type scale, spacing, color, light and dark values.
- [`DESIGN-CLI.md`](https://github.com/DotNetAge/hullo/blob/main/DESIGN-CLI.md) — scaffolder design: command surface, generated tree, release and installation (Homebrew tap, installer script), non-goals.
- [`skills/`](https://github.com/DotNetAge/hullo/tree/main/skills) — the six development skills shipped with each project.
- [`TODO.md`](https://github.com/DotNetAge/hullo/blob/main/TODO.md) — what is unfinished and what is unverified.

## License

MIT — see [LICENSE](https://github.com/DotNetAge/hullo/blob/main/LICENSE).
