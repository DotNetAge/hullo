use gpui_kit::App;
use gpui_kit::component::theme::{Theme, ThemeMode, ThemeRegistry};

/// hullo 的主题定义：亮暗两套，颜色语义与组件层的点分键一一对应。
const HULLO_THEME: &str = include_str!("../themes/hullo.json");

/// 正文字族：macOS 的系统界面字体（gpui 的 `.SystemUIFont`），不钉具体字脸。
///
/// 钉 `SF Pro Text` 会让拉丁与数字走另一套字脸，和系统原生界面差一档；
/// 与基础字重 LIGHT 配对，才是 macOS 原生界面那副观感。
const SANS_FAMILY: &str = ".SystemUIFont";

const LIGHT_NAME: &str = "Hullo Light";
const DARK_NAME: &str = "Hullo Dark";

/// 初始化后立刻安装 hullo 主题。做了三件事：注册主题、选中它、把几何交给主题。
pub fn install(cx: &mut App) {
    if let Err(err) = ThemeRegistry::global_mut(cx).load_themes_from_str(HULLO_THEME) {
        eprintln!("hullo: 主题解析失败，退回组件层缺省主题: {err}");
        return;
    }

    let (light, dark) = {
        let registry = ThemeRegistry::global(cx);
        let themes = registry.themes();
        (themes.get(LIGHT_NAME).cloned(), themes.get(DARK_NAME).cloned())
    };

    Theme::change(ThemeMode::Light, None, cx);

    Theme::update(cx, move |theme| {
        if let Some(light) = light {
            theme.light_theme = light;
        }
        if let Some(dark) = dark {
            theme.dark_theme = dark;
        }
        // 字族与字重成对定：macOS 系统界面字体 + LIGHT。
        theme.font_family = SANS_FAMILY.into();
        // 圆角与窗口圆角按壳的母版定，控件沿用同一套。
        theme.radius = gpui_kit::px(8.);
        theme.radius_lg = gpui_kit::px(12.);
        theme.window_radius = gpui_kit::px(14.);
    });

    // 再切一次，让上面换掉的 light_theme 真正投影到所有窗口。
    Theme::change(ThemeMode::Light, None, cx);
}

/// 界面基础字重。
///
/// macOS 上同名字体、同一字重，gpui 的光栅化（无 gamma 校正的覆盖率贴图）画出来
/// 就是比 Chromium 的灰度抗锯齿粗一档；网页侧 400 的观感在这里要对应到 300。
/// 需要时可用 `HULLO_FONT_WEIGHT=400` 退回常规，做 A/B 对照。
pub fn ui_font_weight() -> gpui_kit::FontWeight {
    match std::env::var("HULLO_FONT_WEIGHT").ok().as_deref() {
        Some("400") | Some("normal") => gpui_kit::FontWeight::NORMAL,
        Some("500") | Some("medium") => gpui_kit::FontWeight::MEDIUM,
        _ => gpui_kit::FontWeight::LIGHT,
    }
}
