//! The app's Rust UI: module declarations, `#[native_module]`, and root component.

pub mod apps;
pub mod autostart;
pub mod launcher;
pub mod quick_entries;
pub mod settings;
pub mod shortcut;
pub mod theme;
pub mod translate;
pub mod tray;
pub mod ui;

use nsh_core::desktop::QuitMode;
use nsh_core::element::desktop::{main_window, register_global_shortcut, set_quit_mode};
use nsh_core::prelude::*;

use apps::{AppEntry, EntryKind};

pub use launcher::launcher_panel;
pub use settings::settings_panel;

/// The app's UI set (`nsh.json` `"rust"`): what a TSX entry may import from
/// `yuan/native` (`README.md`, "Adding a TSX entry").
#[native_module("yuan/native")]
fn native(registry: &mut Registry) {
    registry.register::<App>();
}

/// The application's root component: coordinates global shortcuts, tray,
/// launcher popup, and translate window.
#[component]
pub fn App() -> impl IntoElement {
    set_quit_mode(QuitMode::Explicit);
    main_window().hide();

    let app_owner = Owner::current();

    let open = signal(true);
    let translate_open = signal(false);
    let settings_open = signal(false);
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
    let settings_state = settings::GeneralSettingsState {
        appearance,
        window_opacity,
        launcher_shortcut,
        shortcut_error,
        autostart_enabled,
        autostart_busy,
        autostart_error,
        quick_entries,
    };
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

    let launch_selected = move |app: &AppEntry| {
        match app.kind {
            EntryKind::App => {
                if let Err(err) = apps::launch_app(&app.launch_target) {
                    eprintln!("Failed to launch {}: {}", app.name, err);
                }
            }
            EntryKind::Folder | EntryKind::File | EntryKind::Link => {
                quick_entries::open_quick_entry(app.kind, &app.launch_target);
            }
        }
        open.set(false);
        query.set(String::new());
    };

    let toggle_launcher = move || open.update(|visible| *visible = !*visible);
    let run_translate = move || open_translate_with(None);
    let open_settings = move || {
        open.set(false);
        query.set(String::new());
        autostart::refresh_launch_at_login(app_owner, autostart_enabled);
        settings_open.set(true);
    };

    let initial_shortcut = launcher_shortcut.get_untracked();
    drop(register_global_shortcut(&initial_shortcut, toggle_launcher));
    drop(register_global_shortcut("ctrl+shift+t", move || {
        open.set(false);
        if translate_open.get() {
            translate_open.set(false);
        } else {
            open_translate_with(None);
        }
    }));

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
            shortcut_error,
            new_shortcut,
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

    tray::setup_tray(toggle_launcher, run_translate, &initial_shortcut);

    view().children([
        launcher::launcher_window(
            open,
            all_apps,
            quick_entries,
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
            settings_state,
            on_change_appearance,
            on_change_opacity,
            on_commit_opacity,
            on_update_shortcut,
            on_toggle_autostart,
        )
        .into_element(),
    ])
}
