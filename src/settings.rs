//! 设置窗口与各设置子页面（目前包含「关于」页面，预留通用、快捷键等扩展）。

use nsh_base::theme;
use nsh_core::desktop::{TitleBarOptions, TitleBarStyle, WindowAttributes, WindowKind, WindowPosition};
use nsh_core::element::desktop::{current_window, title_bar, window as app_window};
use nsh_core::prelude::*;

use crate::ui::{about_icon, brand_logo, info_row, link_row, settings_card, sidebar_nav_item};

/// 设置页面导航分类。后期新增设置项（如通用、快捷键、快捷访问）只需在此枚举补充即可。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsTab {
    About,
}

impl SettingsTab {
    /// 侧边栏展示的全部设置分类。
    pub const ALL: &'static [SettingsTab] = &[SettingsTab::About];

    /// 返回分类显示名称。
    pub const fn label(self) -> &'static str {
        match self {
            SettingsTab::About => "关于",
        }
    }

    /// 返回分类对应的导航图标。
    fn icon(self) -> impl IntoElement {
        match self {
            SettingsTab::About => about_icon(),
        }
    }
}

/// 构建独立设置窗口。
pub fn settings_window(open: Signal<bool>) -> impl IntoElement {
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
            settings_panel(move || open.set(false))
        })
}

/// 设置面板主布局：左侧导航栏 + 右侧内容区。
pub fn settings_panel<F>(on_close: F) -> impl IntoElement
where
    F: Fn() + Copy + 'static,
{
    let active_tab = signal(SettingsTab::About);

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
                        move || active_tab.set(tab),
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
            if event.key == "Escape" {
                on_close();
            }
        })
        .child(sidebar)
        .child(view().w(px(1.0)).h_full().bg(move || theme().border))
        .child(detail_pane)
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
