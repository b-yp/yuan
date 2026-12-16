//! 设置窗口与各设置子页面（包含「通用」与「关于」页面）。

use nsh_base::theme;
use nsh_core::desktop::{TitleBarOptions, TitleBarStyle, WindowAttributes, WindowKind, WindowPosition};
use nsh_core::element::desktop::{current_window, title_bar, window as app_window};
use nsh_core::platform::Appearance;
use nsh_core::prelude::*;

use crate::shortcut::DEFAULT_LAUNCHER_SHORTCUT;
use crate::theme::{MAX_WINDOW_OPACITY, MIN_WINDOW_OPACITY};
use crate::ui::{
    about_icon, brand_logo, general_icon, info_row, link_row, reset_shortcut_button, section_title,
    segmented_control, setting_row, setting_slider, setting_switch, settings_card,
    shortcut_recorder, sidebar_nav_item,
};

/// 通用设置页所需的响应式状态集合。
#[derive(Clone, Copy)]
pub struct GeneralSettingsState {
    pub appearance: Signal<Appearance>,
    pub window_opacity: Signal<f32>,
    pub launcher_shortcut: Signal<String>,
    pub shortcut_error: Signal<Option<String>>,
    pub autostart_enabled: Signal<bool>,
    pub autostart_busy: Signal<bool>,
    pub autostart_error: Signal<Option<String>>,
}

/// 设置页面导航分类。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsTab {
    General,
    About,
}

impl SettingsTab {
    /// 侧边栏展示的全部设置分类。
    pub const ALL: &'static [SettingsTab] = &[SettingsTab::General, SettingsTab::About];

    /// 返回分类显示名称。
    pub const fn label(self) -> &'static str {
        match self {
            SettingsTab::General => "通用",
            SettingsTab::About => "关于",
        }
    }

    /// 返回分类对应的导航图标。
    fn icon(self) -> impl IntoElement {
        match self {
            SettingsTab::General => general_icon(),
            SettingsTab::About => about_icon(),
        }
    }
}

/// 构建独立设置窗口。
pub fn settings_window<F1, F2, F3, F4, F5>(
    open: Signal<bool>,
    state: GeneralSettingsState,
    on_change_appearance: F1,
    on_change_opacity: F2,
    on_commit_opacity: F3,
    on_update_shortcut: F4,
    on_toggle_autostart: F5,
) -> impl IntoElement
where
    F1: Fn(Appearance) + Copy + 'static,
    F2: Fn(f32) + Copy + 'static,
    F3: Fn(f32) + Copy + 'static,
    F4: Fn(String) + Copy + 'static,
    F5: Fn(bool) + Copy + 'static,
{
    let mut title_bar_opts = TitleBarOptions::default();
    title_bar_opts.style = TitleBarStyle::Hidden;
    title_bar_opts.height = Some(px(40.0));

    let mut attrs = WindowAttributes::default();
    attrs.title_bar = Some(title_bar_opts);

    app_window()
        .id("settings")
        .kind(WindowKind::Normal)
        .title("Yuan 设置")
        .attributes(attrs)
        .default_size(size(px(720.0), px(500.0)))
        .default_position(WindowPosition::Center)
        .open(open)
        .on_open_change(move |change| open.set(change.open))
        .content(move || {
            current_window().focus();
            settings_panel(
                state,
                on_change_appearance,
                on_change_opacity,
                on_commit_opacity,
                on_update_shortcut,
                on_toggle_autostart,
                move || open.set(false),
            )
        })
}

/// 设置面板主布局：左侧导航栏 + 右侧内容区。
pub fn settings_panel<F1, F2, F3, F4, F5, F6>(
    state: GeneralSettingsState,
    on_change_appearance: F1,
    on_change_opacity: F2,
    on_commit_opacity: F3,
    on_update_shortcut: F4,
    on_toggle_autostart: F5,
    on_close: F6,
) -> impl IntoElement
where
    F1: Fn(Appearance) + Copy + 'static,
    F2: Fn(f32) + Copy + 'static,
    F3: Fn(f32) + Copy + 'static,
    F4: Fn(String) + Copy + 'static,
    F5: Fn(bool) + Copy + 'static,
    F6: Fn() + Copy + 'static,
{
    let active_tab = signal(SettingsTab::General);
    let recording_shortcut = signal(false);

    // 左侧导航栏
    let sidebar = view()
        .w(px(200.0))
        .h_full()
        .bg(move || theme().muted.opacity(0.35))
        .flex_col()
        .child(
            view()
                .h(px(40.0))
                .pl(move || px(16.0) + title_bar().left)
                .pr_4()
                .window_drag(true)
                .flex_row()
                .items_center()
                .gap_2p5()
                .child(brand_logo(22.0))
                .child(
                    text("设置")
                        .text_base()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(move || theme().foreground),
                ),
        )
        .child(
            view()
                .flex_1()
                .p_2()
                .flex_col()
                .gap_1()
                .children(SettingsTab::ALL.iter().copied().map(move |tab| {
                    sidebar_nav_item(
                        tab.label(),
                        tab.icon(),
                        move || active_tab.get() == tab,
                        move || {
                            recording_shortcut.set(false);
                            active_tab.set(tab);
                        },
                    )
                })),
        );

    // 右侧内容区
    let detail_pane = view()
        .flex_1()
        .min_w(px(0.0))
        .h_full()
        .flex_col()
        .child(
            view()
                .h(px(40.0))
                .pl_6()
                .pr(move || px(24.0) + title_bar().right)
                .window_drag(true)
                .flex_row()
                .items_center()
                .border_b_1()
                .border_color(move || theme().border)
                .child(
                    text(move || SharedString::from(active_tab.get().label()))
                        .text_base()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(move || theme().foreground),
                ),
        )
        .child(
            scroll()
                .flex_1()
                .w_full()
                .child(
                    view()
                        .w_full()
                        .p_6()
                        .items_center()
                        .child(when(
                            move || active_tab.get() == SettingsTab::General,
                            move || {
                                general_page(
                                    state,
                                    recording_shortcut,
                                    on_change_appearance,
                                    on_change_opacity,
                                    on_commit_opacity,
                                    on_update_shortcut,
                                    on_toggle_autostart,
                                )
                            },
                        ))
                        .child(when(
                            move || active_tab.get() == SettingsTab::About,
                            about_page,
                        )),
                ),
        );

    view()
        .flex_1()
        .h_full()
        .bg(move || theme().background)
        .flex_row()
        .on_key_down(move |event: &nsh_core::KeyEvent| {
            // 正在录制快捷键时，Escape 仅用于取消录制，不关闭设置窗口。
            if event.key == "Escape" && !recording_shortcut.get() {
                on_close();
            }
        })
        .child(sidebar)
        .child(view().w(px(1.0)).h_full().bg(move || theme().border))
        .child(detail_pane)
}

/// 「通用」设置页面内容。
fn general_page<F1, F2, F3, F4, F5>(
    state: GeneralSettingsState,
    recording_shortcut: Signal<bool>,
    on_change_appearance: F1,
    on_change_opacity: F2,
    on_commit_opacity: F3,
    on_update_shortcut: F4,
    on_toggle_autostart: F5,
) -> impl IntoElement
where
    F1: Fn(Appearance) + Copy + 'static,
    F2: Fn(f32) + Copy + 'static,
    F3: Fn(f32) + Copy + 'static,
    F4: Fn(String) + Copy + 'static,
    F5: Fn(bool) + Copy + 'static,
{
    let controls = view()
        .flex_row()
        .items_center()
        .gap_1p5()
        .child(reset_shortcut_button(
            move || state.launcher_shortcut.get() != DEFAULT_LAUNCHER_SHORTCUT,
            move || {
                recording_shortcut.set(false);
                state.shortcut_error.set(None);
                on_update_shortcut(DEFAULT_LAUNCHER_SHORTCUT.to_owned());
            },
        ))
        .child(shortcut_recorder(
            state.launcher_shortcut,
            recording_shortcut,
            state.shortcut_error,
            on_update_shortcut,
        ));

    view()
        .w_full()
        .max_w(px(460.0))
        .flex_col()
        .gap_5()
        .child(
            view()
                .w_full()
                .flex_col()
                .gap_2()
                .child(section_title("常规"))
                .child(settings_card([
                    setting_row(
                        "外观主题",
                        Some("选择界面显示风格，或跟随系统自动切换"),
                        segmented_control(
                            [
                                ("跟随系统", Appearance::System),
                                ("浅色", Appearance::Light),
                                ("深色", Appearance::Dark),
                            ],
                            move || state.appearance.get(),
                            on_change_appearance,
                        ),
                        true,
                    )
                    .into_element(),
                    setting_row(
                        "窗口透明度",
                        Some("调节主窗口背景不透明度"),
                        setting_slider(
                            move || f64::from(state.window_opacity.get()) * 100.0,
                            f64::from(MIN_WINDOW_OPACITY) * 100.0,
                            f64::from(MAX_WINDOW_OPACITY) * 100.0,
                            1.0,
                            "窗口透明度",
                            move |pct| on_change_opacity((pct / 100.0) as f32),
                            move |pct| on_commit_opacity((pct / 100.0) as f32),
                        ),
                        true,
                    )
                    .into_element(),
                    setting_row(
                        "开机自启",
                        Some("登录系统时自动在后台启动 Yuan"),
                        setting_switch(
                            move || state.autostart_enabled.get(),
                            move || state.autostart_busy.get(),
                            "开机自启",
                            on_toggle_autostart,
                        ),
                        false,
                    )
                    .into_element(),
                ]))
                .child(when(
                    move || state.autostart_error.get().is_some(),
                    move || {
                        text(move || {
                            SharedString::from(state.autostart_error.get().unwrap_or_default())
                        })
                        .px_1()
                        .text_xs()
                        .text_color(move || theme().destructive)
                    },
                )),
        )
        .child(
            view()
                .w_full()
                .flex_col()
                .gap_2()
                .child(section_title("窗口与快捷键"))
                .child(settings_card([setting_row(
                    "显示主窗口",
                    Some("全局快捷键，在任意应用中呼出或隐藏 Yuan"),
                    controls,
                    false,
                )
                .into_element()]))
                .child(when(
                    move || state.shortcut_error.get().is_some(),
                    move || {
                        text(move || {
                            SharedString::from(state.shortcut_error.get().unwrap_or_default())
                        })
                        .px_1()
                        .text_xs()
                        .text_color(move || theme().destructive)
                    },
                )),
        )
}

/// 「关于」页面内容。
fn about_page() -> impl IntoElement {
    let version = concat!("v", env!("CARGO_PKG_VERSION"));

    view()
        .w_full()
        .max_w(px(460.0))
        .flex_col()
        .items_center()
        .gap_6()
        .py_4()
        .child(
            view()
                .flex_col()
                .items_center()
                .gap_3()
                .child(brand_logo(64.0))
                .child(
                    text("Yuan")
                        .text_xl()
                        .font_weight(FontWeight::BOLD)
                        .text_color(move || theme().foreground),
                )
                .child(
                    view()
                        .px_2p5()
                        .py_0p5()
                        .rounded_full()
                        .bg(move || theme().muted)
                        .child(
                            text(version)
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(move || theme().muted_foreground),
                        ),
                )
                .child(
                    text("轻量、高效的桌面应用启动器与效率工具")
                        .text_sm()
                        .text_color(move || theme().muted_foreground),
                ),
        )
        .child(settings_card([
            info_row("应用名称", "Yuan", true).into_element(),
            info_row("当前版本", env!("CARGO_PKG_VERSION"), true).into_element(),
            info_row("技术框架", "Rust · Native Shell", false).into_element(),
        ]))
        // 相关链接卡片：后期有官网后可直接在此追加 link_row
        .child(settings_card([
            link_row(
                "GitHub 仓库",
                "github.com/b-yp/yuan",
                "https://github.com/b-yp/yuan",
                false,
            )
            .into_element(),
        ]))
}
