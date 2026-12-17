//! 应用根组件装配：协调全局快捷键、系统托盘、启动器弹窗、翻译窗口与设置窗口。

use nsh_core::desktop::QuitMode;
use nsh_core::element::desktop::{WindowRef, main_window, register_global_shortcut, set_quit_mode};
use nsh_core::prelude::*;

use crate::apps::AppEntry;
use crate::{
    autostart, commands, launcher, quick_entries, settings, shortcut, theme, translate, tray,
};

/// 应用根组件。
#[component]
pub fn App() -> impl IntoElement {
    set_quit_mode(QuitMode::Explicit);
    main_window().hide();

    let app_owner = Owner::current();

    let open = signal(true);
    let translate_open = signal(false);
    let settings_open = signal(false);
    let settings_win = signal(None::<WindowRef>);
    let initial_appearance = theme::load_appearance();
    theme::apply_appearance(initial_appearance);
    let appearance = signal(initial_appearance);
    let window_opacity = signal(theme::load_window_opacity());
    let launcher_shortcut = signal(shortcut::load_launcher_shortcut());
    let shortcut_error = signal(None::<String>);
    let autostart_enabled = signal(false);
    let autostart_busy = signal(false);
    let autostart_error = signal(None::<String>);
    let quick_entries = signal(quick_entries::load_quick_entries());
    let entry_bindings = signal(shortcut::ensure_default_entry_bindings());
    let entry_hotkey_error = signal(None::<String>);
    let translate_url = signal("https://fanyi.sogou.com/".to_owned());
    let query = signal(String::new());
    let all_apps = signal(Vec::<AppEntry>::new());
    let loading = signal(true);

    launcher::load_apps_async(all_apps, loading);
    autostart::refresh_launch_at_login(app_owner, autostart_enabled);

    let open_translate_with = move |keyword: Option<String>| {
        open.set(false);
        query.set(String::new());
        if let Some(text_value) = keyword.filter(|s| !s.trim().is_empty()) {
            translate_url.set(translate::build_translate_url(&text_value));
            translate_open.set(true);
            return;
        }
        spawn(async move {
            let clip = clipboard_text().await;
            translate_url.set(translate::build_translate_url(&clip));
            translate_open.set(true);
        });
    };

    let open_settings = move || {
        open.set(false);
        query.set(String::new());
        autostart::refresh_launch_at_login(app_owner, autostart_enabled);
        // 窗口已打开（如最小化或被遮挡）时，恢复并聚焦现有窗口
        if settings_open.get_untracked() {
            settings_win.with_untracked(|win| {
                if let Some(win) = win {
                    if win.state().is_some_and(|s| s.minimized) {
                        win.restore();
                    }
                    win.focus();
                }
            });
        } else {
            settings_open.set(true);
        }
    };

    let command_registry = signal(commands::build_builtin_registry(
        open_translate_with,
        open_settings,
        move || {
            loading.set(true);
            launcher::load_apps_async(all_apps, loading);
        },
    ));
    let command_entries = signal(command_registry.with_untracked(|reg| reg.to_root_entries()));
    let settings_state = settings::GeneralSettingsState {
        appearance,
        window_opacity,
        launcher_shortcut,
        shortcut_error,
        autostart_enabled,
        autostart_busy,
        autostart_error,
        quick_entries,
        all_apps,
        command_entries,
        entry_bindings,
        entry_hotkey_error,
    };

    let launch_selected = move |app: &AppEntry| {
        commands::launch_entry(app, command_registry);
        open.set(false);
        query.set(String::new());
    };

    let trigger_entry_by_id = move |entry_id: &str| {
        if entry_id == "ext:translate" {
            open.set(false);
            if translate_open.get_untracked() {
                translate_open.set(false);
            } else {
                open_translate_with(None);
            }
            return;
        }
        if commands::trigger_entry_by_id(entry_id, command_registry, quick_entries, all_apps) {
            open.set(false);
            query.set(String::new());
        }
    };

    let toggle_launcher = move || open.update(|visible| *visible = !*visible);
    let run_translate = move || open_translate_with(None);

    let initial_shortcut = launcher_shortcut.get_untracked();
    drop(register_global_shortcut(&initial_shortcut, toggle_launcher));
    entry_bindings.with_untracked(|map| {
        shortcut::register_all_entry_hotkeys(map, trigger_entry_by_id);
    });

    let resolve_entry_name = move |entry_id: &str| {
        commands::resolve_entry_name(entry_id, command_registry, quick_entries, all_apps)
    };

    let on_change_appearance = move |next| theme::update_appearance(appearance, next);
    let on_change_opacity = move |next| window_opacity.set(theme::clamp_window_opacity(next));
    let on_commit_opacity = move |next| {
        let clamped = theme::clamp_window_opacity(next);
        window_opacity.set(clamped);
        theme::save_window_opacity(clamped);
    };
    let on_update_shortcut = move |new_shortcut: String| {
        shortcut::update_launcher_shortcut(
            app_owner,
            launcher_shortcut,
            entry_bindings,
            shortcut_error,
            new_shortcut,
            resolve_entry_name,
            toggle_launcher,
            move |active| tray::setup_tray(toggle_launcher, run_translate, active),
        );
    };
    let on_toggle_autostart = move |next: bool| {
        autostart::update_launch_at_login(
            app_owner,
            autostart_enabled,
            autostart_busy,
            autostart_error,
            next,
        );
    };
    let on_update_entry_hotkey = move |entry_id: String, new_shortcut: String| {
        shortcut::update_entry_hotkey(
            app_owner,
            entry_bindings,
            launcher_shortcut,
            entry_hotkey_error,
            entry_id,
            new_shortcut,
            resolve_entry_name,
            trigger_entry_by_id,
        );
    };
    let on_clear_entry_hotkey = move |entry_id: String| {
        shortcut::clear_entry_hotkey(entry_bindings, &entry_id);
    };

    tray::setup_tray(toggle_launcher, run_translate, &initial_shortcut);

    view().children([
        launcher::launcher_window(
            open,
            all_apps,
            quick_entries,
            command_entries,
            entry_bindings,
            loading,
            query,
            window_opacity,
            move || open.set(false),
            open_translate_with,
            launch_selected,
            open_settings,
        )
        .into_element(),
        translate::translate_window(translate_open, translate_url).into_element(),
        settings::settings_window(
            settings_open,
            settings_win,
            settings_state,
            on_change_appearance,
            on_change_opacity,
            on_commit_opacity,
            on_update_shortcut,
            on_toggle_autostart,
            on_update_entry_hotkey,
            on_clear_entry_hotkey,
        )
        .into_element(),
    ])
}
