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
- **Zero prebuilt plugins** — the framework ships no business entries. A fresh project starts as a clean skeleton.
- **Declarative assembly** — plugins write entries into registries from `declare`; they never touch layout or shell state.
- **One mediator** — every change to shell state goes through `ShellHost`. Views hold no orchestration power, so coupling lives in exactly one place.
- **Detail as a slot plus a pool** — closing does not destroy. The entry returns to a pool and comes back with its view context intact.
- **Five surfaces** — toolbar (mountable per content or detail pane), sheet (stackable), overlay, floater, settings page.
- **Two themes, one token set** — light and dark share the same color tokens; widgets read tokens and never hard-code colors.
- **Native window feel** — macOS blurred background, traffic-light position, hidden system title bar.

## Quick start

Requires Rust nightly:

```bash
rustup toolchain install nightly
```

```toml
# Cargo.toml
[dependencies]
hullo = { git = "https://github.com/DotNetAge/hullo" }
```

> Not published to crates.io yet — use the git dependency for now.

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
- [`TODO.md`](https://github.com/DotNetAge/hullo/blob/main/TODO.md) — what is unfinished and what is unverified.

## License

MIT — see [LICENSE](https://github.com/DotNetAge/hullo/blob/main/LICENSE).
