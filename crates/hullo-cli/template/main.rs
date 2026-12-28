//! hullo 宿主骨架：壳、三栏与槽位都由 hullo 给出，这里只写插件声明。

use hullo::gpui_kit::assets::IconName;
use hullo::gpui_kit::component::v_flex;
use hullo::gpui_kit::*;
use hullo::surfaces::{ContentEntry, Row, Section};
use hullo::{App, AppEntry, Plugin, StartupError, View, run_with_assets};

struct HomeView;

impl Render for HomeView {
    fn render(&mut self, _: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .size_full()
            .p_6()
            .gap_2()
            .child(div().text_lg().child("__APP__"))
            .child(div().text_sm().child("壳、侧栏、内容、详情都由 hullo 提供，这里只写插件声明。"))
    }
}

/// 起步插件：一节、一行、一条内容，够看清三栏怎么长出来。
struct Starter;

impl Plugin for Starter {
    fn declare(&self, app: &mut App) -> Result<(), StartupError> {
        app.sidebar().title("__APP__").subtitle("0.1");

        app.sidebar()
            .section(Section::new("start").title("开始").order(10))
            .row(Row::nav("home", "首页").icon(IconName::House));

        app.content()
            .entry(
                ContentEntry::new("home", View::new(|_, cx| cx.new(|_| HomeView).into()))
                    .title("首页")
                    .order(0),
            )
            .activate("home");

        Ok(())
    }
}

struct Workspace;

impl AppEntry for Workspace {
    fn initialize(&mut self, app: &mut App) -> Result<(), StartupError> {
        app.install(Starter);
        Ok(())
    }
}

fn main() {
    if let Err(err) = run_with_assets(Workspace, hullo::gpui_kit::assets::AllAssets) {
        eprintln!("启动失败: {err}");
    }
}
