//! hullo 最小示例：一个邮件客户端的三栏母版。
//!
//! 运行：`cargo run -p hello`
//!
//! 它演示四件事：
//! 1. 宿主只实现一个 `initialize`，界面骨架完全由 hullo 给出；
//! 2. 侧栏、内容、详情都是声明出来的数据，没有一行布局代码；
//! 3. 三栏可拖宽、不可重排（Dock 锁定）；
//! 4. 详情开合由壳的意图服务决定，视图不碰编排状态。

use hullo::gpui_kit::assets::IconName;
use hullo::gpui_kit::component::{
    ActiveTheme as _,
    button::{Button, ButtonVariants as _},
    h_flex, v_flex,
};
use hullo::gpui_kit::*;
use hullo::surfaces::chrome::Slot;
use hullo::surfaces::detail::WidthMode;
use hullo::surfaces::sidebar::Badge;
use hullo::surfaces::{ContentEntry, DetailEntry, Row, Section, SheetEntry, ToolbarEntry};
use hullo::{App, AppEntry, Plugin, StartupError, View, run_with_assets};

struct InboxView;

impl Render for InboxView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let border = cx.theme().border;
        let muted = cx.theme().muted_foreground;

        let mut list = v_flex().size_full().p_4().gap_2();
        for (from, subject, time) in [
            ("林清", "hullo 的三栏母版已经跑起来了", "09:41"),
            ("周野", "Dock 锁定之后分隔条仍然可拖", "09:12"),
            ("陈默", "详情用显示位加池，关掉再开还在", "08:57"),
            ("苏晚", "插件只写声明，不写布局", "昨天"),
        ] {
            list = list.child(
                h_flex()
                    .gap_3()
                    .items_center()
                    .px_3()
                    .py_2()
                    .rounded(px(12.))
                    .border_b(px(1.))
                    .border_color(border)
                    .child(div().w(px(72.)).text_sm().child(from))
                    .child(div().flex_1().text_sm().child(subject))
                    .child(div().text_xs().text_color(muted).child(time)),
            );
        }
        list
    }
}

struct SentView;

impl Render for SentView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        div()
            .size_full()
            .items_center()
            .justify_center()
            .text_sm()
            .text_color(muted)
            .child("已发送里没有内容")
    }
}

struct ArchiveView;

impl Render for ArchiveView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        div()
            .size_full()
            .items_center()
            .justify_center()
            .text_sm()
            .text_color(muted)
            .child("归档里没有内容")
    }
}

/// 详情视图。它自己不知道如何关闭——那是壳的事。
struct MailDetail {
    from: &'static str,
    subject: &'static str,
    body: &'static str,
}

impl Render for MailDetail {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        v_flex()
            .size_full()
            .p_4()
            .gap_3()
            .child(div().text_lg().child(self.subject))
            .child(div().text_xs().text_color(muted).child(self.from))
            .child(div().text_sm().child(self.body))
    }
}

struct SentDetail;

impl Render for SentDetail {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        v_flex()
            .size_full()
            .p_4()
            .gap_3()
            .child(div().text_lg().child("已发送详情"))
            .child(div().text_sm().text_color(muted).child("发出去的邮件在这里看。"))
    }
}

struct MarkRead;

impl Render for MarkRead {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Button::new("mark-read")
            .ghost()
            .icon(IconName::Check)
            .on_click(cx.listener(|_, _, _, _| {}))
    }
}

/// 抽屉（Sheet）的内容面：一个写信工作面。
struct ComposeSheet;

impl Render for ComposeSheet {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let border = cx.theme().border;
        let mut body = v_flex().size_full().p_6().gap_4();
        for (label, value) in [
            ("收件人", "lin.qing@example.com"),
            ("主题", "hullo 的三栏母版已经跑起来了"),
        ] {
            body = body.child(
                h_flex()
                    .gap_4()
                    .items_center()
                    .pb_3()
                    .border_b(px(1.))
                    .border_color(border)
                    .child(div().w(px(64.)).text_sm().text_color(muted).child(label))
                    .child(div().flex_1().text_sm().child(value)),
            );
        }
        body.child(
            div()
                .flex_1()
                .text_sm()
                .text_color(muted)
                .child("抽屉铺满整窗，覆盖侧栏与内容区；标题条与关闭钮由壳固有渲染，插件只给标题与内容面。"),
        )
    }
}

/// 抽屉底栏：动作条，钉在底部。
struct ComposeTrail;

impl Render for ComposeTrail {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        h_flex()
            .gap_2()
            .items_center()
            .child(
                Button::new("compose-send")
                    .label("发送")
                    .on_click(cx.listener(|_, _, _, _| {})),
            )
            .child(
                Button::new("compose-draft")
                    .ghost()
                    .label("存草稿")
                    .on_click(cx.listener(|_, _, _, _| {})),
            )
    }
}

/// 组件库的按钮与徽标在 `hullo` 里被同名类型遮住，示例里用两个小助手取原物。
fn gpui_kit_button() -> hullo::gpui_kit::component::button::Button {
    hullo::gpui_kit::component::button::Button::new("add-mail")
}

fn gpui_kit_badge(count: usize) -> hullo::gpui_kit::component::badge::Badge {
    hullo::gpui_kit::component::badge::Badge::new().count(count)
}

struct Mail;

impl Plugin for Mail {
    fn declare(&self, app: &mut App) -> Result<(), StartupError> {
        app.sidebar()
            .title("hullo")
            .subtitle("0.1 · 邮件示例");

        // 宿主自建整栏内容的验证开关：置 HULLO_HOST_SIDEBAR=1，侧栏不再由壳画行，
        // 而是宿主用组件库的 Sidebar 自己搭（键盘导航、无障碍角色、Badge 都来自组件）。
        if std::env::var_os("HULLO_HOST_SIDEBAR").is_some() {
            app.sidebar().content(|region, _window, _cx| {
                use hullo::sidebar_kit::{Sidebar, SidebarGroup, SidebarMenu, SidebarMenuItem};
                let inbox_active = region.selected.as_ref().is_some_and(|id| id.as_str() == "inbox");
                let groups = SidebarGroup::new("工作区")
                    .suffix(|_, _| {
                        {
                            use hullo::gpui_kit::component::Sizable as _;
                            gpui_kit_button()
                                .ghost()
                                .xsmall()
                                .icon(hullo::assets::IconName::Plus)
                                .into_any_element()
                        }
                    })
                    .child(
                        SidebarMenu::new()
                            .child(
                                SidebarMenuItem::new("收件箱")
                                    .id("inbox")
                                    .icon(hullo::assets::IconName::Inbox)
                                    .active(inbox_active),
                            )
                            .child(
                                SidebarMenuItem::new("已发送")
                                    .id("sent")
                                    .icon(hullo::assets::IconName::Send)
                                    .suffix(|_, _| gpui_kit_badge(3).into_any_element()),
                            )
                            .child(
                                SidebarMenuItem::new("归档")
                                    .id("archive")
                                    .icon(hullo::assets::IconName::Archive),
                            ),
                    );
                Sidebar::new("host-sidebar")
                    .collapsed_width(hullo::ui::RAIL_WIDTH)
                    .w(px(hullo::ui::SIDEBAR_WIDTH))
                    .collapsed(region.compact)
                    .child(groups)
                    .into_any_element()
            });
        }

        app.sidebar()
            .section(Section::new("work").title("工作区"))
            .row(Row::nav("inbox", "收件箱").icon(IconName::Inbox))
            .row(Row::nav("sent", "已发送").icon(IconName::Send).badge(Badge::Count(3)))
            .row(Row::nav("archive", "归档").icon(IconName::Archive).trailing("昨天"));

        app.sidebar()
            .section(Section::new("mail").title("邮件"))
            .row(Row::action("compose", "写邮件").icon(IconName::PenLine));

        app.content()
            .tab(hullo::surfaces::tab_entry(
                "mail-file",
                hullo::surfaces::TabIntent::View,
                |_| true,
                |_path| View::new(|_, cx| cx.new(|_| SentView).into()),
            ))
            .entry(
                ContentEntry::new("inbox", View::new(|_, cx| cx.new(|_| InboxView).into()))
                    .title("收件箱")
                    .order(0),
            )
            .entry(
                ContentEntry::new("sent", View::new(|_, cx| cx.new(|_| SentView).into()))
                    .title("已发送")
                    .order(1),
            )
            .entry(
                ContentEntry::new("archive", View::new(|_, cx| cx.new(|_| ArchiveView).into()))
                    .title("归档")
                    .order(2),
            )
            .activate("inbox");

        app.detail().entry(
            DetailEntry::new(
                "inbox",
                "邮件详情",
                View::new(|_, cx| {
                    cx.new(|_| MailDetail {
                        from: "林清",
                        subject: "hullo 的三栏母版已经跑起来了",
                        body: "侧栏、内容、详情三栏由 Dock 承担布局，锁定后不可重排，分隔条仍然可以拖动。\n\n插件只写声明：哪一节、哪一行、哪一条内容、哪一个详情，以及它们挂在什么位置。",
                    })
                    .into()
                }),
            )
            .icon(IconName::Mail)
            .owner("inbox")
            .width(WidthMode::Preferred(360))
            .tool(View::new(|_, cx| cx.new(|_| MarkRead).into())),
        );

        app.detail().entry(
            DetailEntry::new(
                "sent",
                "已发送详情",
                View::new(|_, cx| cx.new(|_| SentDetail).into()),
            )
            .icon(IconName::Send)
            .owner("sent")
            .width(WidthMode::Preferred(360)),
        );

        app.toolbar().entry(
            ToolbarEntry::new(
                "detail-mark-read",
                Slot::Trailing,
                View::new(|_, cx| cx.new(|_| MarkRead).into()),
            )
            .owned_by("inbox")
            .in_detail(),
        );

        // 启动就停在收件箱并展示首封邮件：母版不是从空面开始。
        app.sidebar().select("inbox");
        hullo::show_detail(app, "inbox");

        // 占满档的真机验证开关：置 HULLO_DEMO_EXPAND=1 启动即停在占满形态。
        if std::env::var_os("HULLO_DEMO_EXPAND").is_some() {
            hullo::expand_detail(app);
        }

        // 抽屉的真机验证开关：置 HULLO_DEMO_SHEET=1 启动即压一层抽屉。
        if std::env::var_os("HULLO_DEMO_SHEET").is_some() {
            app.sheet().push(
                SheetEntry::new(
                    "compose",
                    "新建邮件",
                    View::new(|_, cx| cx.new(|_| ComposeSheet).into()),
                )
                .trail(View::new(|_, cx| cx.new(|_| ComposeTrail).into())),
            );
        }

        Ok(())
    }
}

/// 示例的控制面提供者：给插件自己的动作补上语义节点与调用表。
#[cfg(feature = "agent")]
struct MailAgent {
    host: hullo::app::HostSlot,
}

#[cfg(feature = "agent")]
impl hullo::agent::AgentProvider for MailAgent {
    fn nodes(&self) -> Vec<hullo::agent::AgentNode> {
        vec![hullo::agent::AgentNode::new("mail:compose", "button", "写邮件")]
    }

    fn invokes(&self) -> Vec<hullo::agent::AgentInvoke> {
        use hullo::agent::{AgentArg, AgentArgType, AgentEffect, AgentInvoke};
        vec![
            AgentInvoke::new("mail.compose", "打开写信抽屉（可带收件人与主题）")
                .with_effects([AgentEffect::Write])
                .with_arg(AgentArg::optional("to", AgentArgType::String))
                .with_arg(AgentArg::optional("subject", AgentArgType::String)),
        ]
    }

    fn invoke(
        &self,
        name: &str,
        args: &serde_json::Value,
        cx: &mut hullo::gpui_kit::App,
    ) -> Result<serde_json::Value, String> {
        if name != "mail.compose" {
            return Err(format!("unsupported_op: unknown invoke `{name}`"));
        }
        let host = self
            .host
            .borrow()
            .clone()
            .ok_or_else(|| "not_found: 壳尚未就绪".to_string())?;
        let entry = SheetEntry::new(
            "compose",
            "新建邮件",
            View::new(|_, cx| cx.new(|_| ComposeSheet).into()),
        )
        .trail(View::new(|_, cx| cx.new(|_| ComposeTrail).into()));
        host.open_sheet(entry, cx)
            .map_err(|err| format!("not_found: {err}"))?;
        Ok(serde_json::json!({
            "sheet": "compose",
            "to": args.get("to").cloned().unwrap_or(serde_json::Value::Null),
            "subject": args.get("subject").cloned().unwrap_or(serde_json::Value::Null),
        }))
    }

    fn click(&self, id: &str, cx: &mut hullo::gpui_kit::App) -> Result<(), String> {
        if id == "mail:compose" {
            self.invoke("mail.compose", &serde_json::Value::Null, cx)
                .map(|_| ())
        } else {
            Err(format!("not_found: `{id}` is not a mail action"))
        }
    }
}

struct Workspace;

impl AppEntry for Workspace {
    fn initialize(&mut self, app: &mut App) -> Result<(), StartupError> {
        app.install(Mail);
        #[cfg(feature = "agent")]
        {
            hullo_agent::install(app, "hello");
            let host = app.host_slot();
            app.agent_provider(MailAgent { host });
        }
        Ok(())
    }
}

fn main() {
    // 整套 lucide 图标：示例用到 Mail / Send / Archive / PenLine 等默认集之外的图标。
    if let Err(err) = run_with_assets(Workspace, hullo::gpui_kit::assets::AllAssets) {
        eprintln!("hullo 启动失败: {err}");
    }
}
