use gpui_kit::App;
use gpui_kit::component::theme::{Theme, ThemeMode, ThemeRegistry};

/// hullo 的主题定义：亮暗两套，颜色语义与组件层的点分键一一对应。
const HULLO_THEME: &str = include_str!("../../../themes/hullo.json");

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
        // 圆角与窗口圆角按壳的母版定，控件沿用同一套。
        theme.radius = gpui_kit::px(8.);
        theme.radius_lg = gpui_kit::px(12.);
        theme.window_radius = gpui_kit::px(14.);
    });

    // 再切一次，让上面换掉的 light_theme 真正投影到所有窗口。
    Theme::change(ThemeMode::Light, None, cx);
}
