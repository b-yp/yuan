//! 「通用」设置页面。

use nsh_base::theme;
use nsh_core::platform::Appearance;
use nsh_core::prelude::*;

use crate::shortcut::DEFAULT_LAUNCHER_SHORTCUT;
use crate::theme::{MAX_WINDOW_OPACITY, MIN_WINDOW_OPACITY};
use crate::ui::{
    reset_shortcut_button, section_title, segmented_control, setting_row, setting_slider,
    setting_switch, settings_card, shortcut_recorder,
};

use super::GeneralSettingsState;

/// 「通用」设置页面内容。
pub(super) fn general_page<F1, F2, F3, F4, F5>(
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
