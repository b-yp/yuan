//! 设置窗口与主框架布局（左侧导航栏 + 右侧内容区）。

mod about;
mod general;
mod quick_entries;
mod shortcuts;

use nsh_base::theme;
use nsh_core::desktop::{TitleBarOptions, TitleBarStyle, WindowAttributes, WindowKind, WindowPosition};
use nsh_core::element::desktop::{WindowRef, current_window, title_bar, window as app_window};
use nsh_core::platform::Appearance;
use nsh_core::prelude::*;

use crate::apps::AppEntry;
use crate::bindings::EntryBindings;
use crate::extensions::ExtensionHost;
use crate::quick_entries::QuickEntry;
use crate::ui::{
    about_icon, brand_logo, extension_icon, extension_info_section, extension_settings_header,
    general_icon, keyboard_icon, quick_entry_icon, sidebar_nav_item, update_notice,
};
use crate::updater::UpdateState;

use self::about::about_page;
use self::general::general_page;
use self::quick_entries::quick_entries_page;
use self::shortcuts::shortcuts_page;

/// 设置窗口所需的响应式状态集合。
#[derive(Clone, Copy)]
pub struct GeneralSettingsState {
    pub appearance: Signal<Appearance>,
    pub window_opacity: Signal<f32>,
    pub launcher_shortcut: Signal<String>,
    pub shortcut_error: Signal<Option<String>>,
    pub autostart_enabled: Signal<bool>,
    pub autostart_busy: Signal<bool>,
    pub autostart_error: Signal<Option<String>>,
    pub quick_entries: Signal<Vec<QuickEntry>>,
    pub all_apps: Signal<Vec<AppEntry>>,
    pub command_entries: Signal<Vec<AppEntry>>,
    pub entry_bindings: Signal<EntryBindings>,
    pub entry_hotkey_error: Signal<Option<String>>,
    pub active_tab: Signal<SettingsTab>,
    pub update: UpdateState,
}

/// 设置页面导航分类。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsTab {
    General,
    QuickEntries,
    Shortcuts,
    About,
    Extension(&'static str),
}

impl SettingsTab {
    /// 侧边栏展示的全部核心设置分类。
    pub const ALL: &'static [SettingsTab] = &[
        SettingsTab::General,
        SettingsTab::QuickEntries,
        SettingsTab::Shortcuts,
        SettingsTab::About,
    ];

    /// 返回分类显示名称（扩展分类优先使用扩展自身名称）。
    pub fn label(self, extensions: &ExtensionHost) -> &'static str {
        match self {
            SettingsTab::General => "通用",
            SettingsTab::QuickEntries => "快捷入口",
            SettingsTab::Shortcuts => "快捷键",
            SettingsTab::About => "关于",
            SettingsTab::Extension(id) => extensions
                .find(id)
                .map(|ext| ext.name())
                .unwrap_or("扩展"),
        }
    }

    /// 返回分类对应的导航图标（仅核心分类使用）。
    fn icon(self) -> impl IntoElement {
        match self {
            SettingsTab::General => general_icon().into_element(),
            SettingsTab::QuickEntries => quick_entry_icon().into_element(),
            SettingsTab::Shortcuts => keyboard_icon().into_element(),
            SettingsTab::About => about_icon().into_element(),
            SettingsTab::Extension(_) => extension_icon(16.0).into_element(),
        }
    }
}

/// 构建独立设置窗口。
#[allow(clippy::too_many_arguments)]
pub fn settings_window<F1, F2, F3, F4, F5, F6, F7>(
    open: Signal<bool>,
    window_ref: Signal<Option<WindowRef>>,
    state: GeneralSettingsState,
    extensions: ExtensionHost,
    on_change_appearance: F1,
    on_change_opacity: F2,
    on_commit_opacity: F3,
    on_update_shortcut: F4,
    on_toggle_autostart: F5,
    on_update_entry_hotkey: F6,
    on_clear_entry_hotkey: F7,
) -> impl IntoElement
where
    F1: Fn(Appearance) + Copy + 'static,
    F2: Fn(f32) + Copy + 'static,
    F3: Fn(f32) + Copy + 'static,
    F4: Fn(String) + Copy + 'static,
    F5: Fn(bool) + Copy + 'static,
    F6: Fn(String, String) + Copy + 'static,
    F7: Fn(String) + Copy + 'static,
{
    let mut title_bar_opts = TitleBarOptions::default();
    title_bar_opts.style = TitleBarStyle::Hidden;
    title_bar_opts.height = Some(px(40.0));

    let mut attrs = WindowAttributes::default();
    attrs.title_bar = Some(title_bar_opts);
    attrs.min_size = Some(Some(size(px(660.0), px(440.0))));

    app_window()
        .id("settings")
        .kind(WindowKind::Normal)
        .title("Yuan 设置")
        .attributes(attrs)
        .default_size(size(px(720.0), px(500.0)))
        .default_position(WindowPosition::Center)
        .open(open)
        .on_open_change(move |change| {
            open.set(change.open);
            if !change.open {
                window_ref.set(None);
            }
        })
        .content(move || {
            let win = current_window();
            window_ref.set(Some(win.clone()));
            win.focus();
            settings_panel(
                state,
                extensions.clone(),
                on_change_appearance,
                on_change_opacity,
                on_commit_opacity,
                on_update_shortcut,
                on_toggle_autostart,
                on_update_entry_hotkey,
                on_clear_entry_hotkey,
                move || open.set(false),
            )
        })
}

/// 设置面板主布局：左侧导航栏 + 右侧内容区。
#[allow(clippy::too_many_arguments)]
pub fn settings_panel<F1, F2, F3, F4, F5, F6, F7, F8>(
    state: GeneralSettingsState,
    extensions: ExtensionHost,
    on_change_appearance: F1,
    on_change_opacity: F2,
    on_commit_opacity: F3,
    on_update_shortcut: F4,
    on_toggle_autostart: F5,
    on_update_entry_hotkey: F6,
    on_clear_entry_hotkey: F7,
    on_close: F8,
) -> impl IntoElement
where
    F1: Fn(Appearance) + Copy + 'static,
    F2: Fn(f32) + Copy + 'static,
    F3: Fn(f32) + Copy + 'static,
    F4: Fn(String) + Copy + 'static,
    F5: Fn(bool) + Copy + 'static,
    F6: Fn(String, String) + Copy + 'static,
    F7: Fn(String) + Copy + 'static,
    F8: Fn() + Copy + 'static,
{
    let active_tab = state.active_tab;
    let update = state.update;
    let recording_shortcut = signal(false);
    let settings_extensions = extensions.settings_extensions();
    let has_extensions = !settings_extensions.is_empty();

    // 左侧导航栏（核心设置 + 分割线 + 扩展专属设置）
    let core_nav = view()
        .flex_col()
        .gap_1()
        .children(SettingsTab::ALL.iter().copied().map(move |tab| {
            let tab_label = match tab {
                SettingsTab::General => "通用",
                SettingsTab::QuickEntries => "快捷入口",
                SettingsTab::Shortcuts => "快捷键",
                SettingsTab::About => "关于",
                SettingsTab::Extension(_) => "扩展",
            };
            let nav_item = sidebar_nav_item(
                tab_label,
                tab.icon(),
                move || active_tab.get() == tab,
                move || {
                    recording_shortcut.set(false);
                    active_tab.set(tab);
                },
            );
            if tab == SettingsTab::About {
                view()
                    .w_full()
                    .relative()
                    .child(nav_item)
                    .child(when(
                        move || update.phase.with(|p| p.has_badge()),
                        move || {
                            view()
                                .absolute()
                                .right_3()
                                .top(px(14.0))
                                .size(px(7.0))
                                .rounded_full()
                                .bg(move || theme().primary)
                        },
                    ))
                    .into_element()
            } else {
                nav_item.into_element()
            }
        }));

    let mut sidebar_body = view().flex_1().min_h(px(0.0)).p_2().flex_col().child(core_nav);
    if has_extensions {
        let ext_nav = scroll().flex_1().min_h(px(0.0)).child(
            view()
                .flex_col()
                .gap_1()
                .children(settings_extensions.iter().map(move |ext| {
                    let ext_id = ext.id();
                    let ext_name = ext.name();
                    let tab = SettingsTab::Extension(ext_id);
                    sidebar_nav_item(
                        ext_name,
                        ext.settings_icon(),
                        move || active_tab.get() == tab,
                        move || {
                            recording_shortcut.set(false);
                            active_tab.set(tab);
                        },
                    )
                })),
        );
        sidebar_body = sidebar_body
            .child(view().my_2().mx_1().h(px(1.0)).bg(move || theme().border))
            .child(
                view()
                    .px_2p5()
                    .pb_1()
                    .child(
                        text("扩展")
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(move || theme().muted_foreground),
                    ),
            )
            .child(ext_nav);
    }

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
        .child(sidebar_body);

    let extensions_for_title = extensions.clone();
    let extensions_for_body = extensions.clone();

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
                    text(move || SharedString::from(active_tab.get().label(&extensions_for_title)))
                        .text_base()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(move || theme().foreground),
                ),
        )
        .child(when(
            move || active_tab.get() != SettingsTab::Shortcuts,
            move || {
                let ext_host = extensions_for_body.clone();
                scroll().flex_1().w_full().child(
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
                            move || active_tab.get() == SettingsTab::QuickEntries,
                            move || quick_entries_page(state.quick_entries),
                        ))
                        .child(when(
                            move || active_tab.get() == SettingsTab::About,
                            move || about_page(update),
                        ))
                        .children(ext_host.settings_extensions().into_iter().map(move |ext| {
                            let tab = SettingsTab::Extension(ext.id());
                            when(
                                move || active_tab.get() == tab,
                                move || {
                                    let mut page = view().w_full().flex_col().gap_5().child(
                                        extension_settings_header(
                                            ext.settings_header_icon(),
                                            ext.name(),
                                            ext.description(),
                                        ),
                                    );
                                    if let Some(prefs) = ext.render_settings() {
                                        page = page.child(prefs);
                                    }
                                    page.child(extension_info_section(
                                        ext.name(),
                                        ext.id(),
                                        ext.command_prefixes(),
                                    ))
                                },
                            )
                        })),
                )
            },
        ))
        .child(when(
            move || active_tab.get() == SettingsTab::Shortcuts,
            move || {
                view()
                    .flex_1()
                    .min_h(px(0.0))
                    .w_full()
                    .p_6()
                    .items_center()
                    .child(shortcuts_page(
                        state,
                        on_update_entry_hotkey,
                        on_clear_entry_hotkey,
                    ))
            },
        ));

    view()
        .flex_1()
        .h_full()
        .relative()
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
        .child(update_notice(update, move || {
            recording_shortcut.set(false);
            active_tab.set(SettingsTab::About);
        }))
}
