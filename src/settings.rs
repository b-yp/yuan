//! 设置窗口与各设置子页面（包含「通用」与「关于」页面）。

use nsh_base::{button, input, theme, tooltip};
use nsh_core::desktop::{TitleBarOptions, TitleBarStyle, WindowAttributes, WindowKind, WindowPosition};
use nsh_core::element::desktop::{WindowRef, current_window, title_bar, window as app_window};
use nsh_core::platform::Appearance;
use nsh_core::prelude::*;

use crate::apps::{self, AppEntry, EntryKind};
use crate::bindings::{self, EntryBindings};
use crate::extensions::ExtensionHost;
use crate::quick_entries::{self, AddResult, QuickEntry, QuickEntryKind};
use crate::shortcut::DEFAULT_LAUNCHER_SHORTCUT;
use crate::theme::{MAX_WINDOW_OPACITY, MIN_WINDOW_OPACITY};
use crate::ui::{
    about_icon, app_icon, brand_logo, clearable_shortcut_recorder, command_icon, edit_icon,
    extension_icon, extension_info_section, extension_settings_header, file_icon, folder_icon,
    general_icon, info_row, keyboard_icon, link_icon, link_row, quick_entry_icon,
    reset_shortcut_button, section_title, segmented_control, setting_row, setting_slider,
    setting_switch, settings_card, shortcut_recorder, sidebar_nav_item, trash_icon, upload_icon,
};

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
    let active_tab = signal(SettingsTab::General);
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
            sidebar_nav_item(
                tab_label,
                tab.icon(),
                move || active_tab.get() == tab,
                move || {
                    recording_shortcut.set(false);
                    active_tab.set(tab);
                },
            )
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
                            about_page,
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

/// 「快捷入口」设置页面内容：支持拖入文件/文件夹、粘贴或输入链接，以及名称管理。
fn quick_entries_page(entries: Signal<Vec<QuickEntry>>) -> impl IntoElement {
    let dragging_over = signal(false);
    let manual_input = signal(String::new());
    let editing_id = signal(None::<String>);
    let editing_name = signal(String::new());
    let status_message = signal(None::<(String, bool)>);

    let set_feedback = move |result: AddResult, empty_hint: &str| {
        if result.added > 0 {
            let mut msg = format!("已添加 {} 项", result.added);
            if result.skipped > 0 {
                msg.push_str(&format!("，跳过 {} 项重复", result.skipped));
            }
            if result.invalid > 0 {
                msg.push_str(&format!("，{} 项无效", result.invalid));
            }
            status_message.set(Some((msg, false)));
        } else if result.skipped > 0 {
            status_message.set(Some(("目标已存在，已跳过重复项".to_owned(), false)));
        } else if result.invalid > 0 {
            status_message.set(Some((
                "未识别到有效的文件路径或 http(s) 链接".to_owned(),
                true,
            )));
        } else {
            status_message.set(Some((empty_hint.to_owned(), true)));
        }
    };

    let paste_from_clipboard = move || {
        spawn(async move {
            let clip = clipboard_text().await;
            let trimmed = clip.trim();
            if trimmed.is_empty() {
                status_message.set(Some(("剪贴板为空，请先复制链接或路径".to_owned(), true)));
                return;
            }
            let result = quick_entries::add_from_text(entries, trimmed);
            set_feedback(result, "未识别到有效的链接或路径");
        });
    };

    let pick_folders = move || {
        spawn(async move {
            if let Ok(paths) = file_dialog().open_folders().await
                && !paths.is_empty()
            {
                let result = quick_entries::add_paths(entries, paths);
                set_feedback(result, "未选择有效文件夹");
            }
        });
    };

    let pick_files = move || {
        spawn(async move {
            if let Ok(paths) = file_dialog().open_files().await
                && !paths.is_empty()
            {
                let result = quick_entries::add_paths(entries, paths);
                set_feedback(result, "未选择有效文件");
            }
        });
    };

    let submit_manual_input = move |raw: &str| {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return;
        }
        let result = quick_entries::add_from_text(entries, trimmed);
        if result.added > 0 || result.skipped > 0 {
            manual_input.set(String::new());
        }
        set_feedback(result, "请输入有效的 http(s) 链接或本地路径");
    };

    // 页面内按下 Ctrl+V / Cmd+V 时，若未处于重命名或输入框编辑态，则直接读取剪贴板添加。
    on_key("mod+v", move |_| {
        if editing_id.get_untracked().is_some() {
            return;
        }
        if !manual_input.with_untracked(|v| v.is_empty()) {
            return;
        }
        paste_from_clipboard();
    });

    let picker_btn = |label: &'static str, on_press: Box<dyn Fn() + 'static>| {
        button()
            .on_press(move || on_press())
            .accessibility_label(label)
            .h(px(32.0))
            .px_2p5()
            .rounded(px(6.0))
            .bg(move || theme().card)
            .border_1()
            .border_color(move || theme().border)
            .items_center()
            .justify_center()
            .transition_colors()
            .transition_transform()
            .hover(|s| s.bg(move || theme().accent.opacity(0.6)))
            .active(|s| s.scale(0.97).opacity(0.85))
            .focus_visible(|s| s.outline(px(2.0)).outline_color(move || theme().ring))
            .child(
                text(label)
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(move || theme().foreground),
            )
    };

    // 独立的虚线拖拽框：保留足够留白，仅承载图标与核心拖放/粘贴提示。
    let drop_zone = view()
        .w_full()
        .py_6()
        .px_6()
        .rounded(px(12.0))
        .border_1()
        .border_dashed()
        .border_color(move || {
            if dragging_over.get() {
                theme().primary
            } else {
                theme().border
            }
        })
        .bg(move || {
            if dragging_over.get() {
                theme().primary.opacity(0.08)
            } else {
                theme().muted.opacity(0.25)
            }
        })
        .flex_col()
        .items_center()
        .gap_2p5()
        .transition_colors()
        .child(
            view()
                .size(px(36.0))
                .rounded(px(10.0))
                .bg(move || {
                    if dragging_over.get() {
                        theme().primary.opacity(0.16)
                    } else {
                        theme().background.opacity(0.9)
                    }
                })
                .border_1()
                .border_color(move || {
                    if dragging_over.get() {
                        theme().primary.opacity(0.35)
                    } else {
                        theme().border
                    }
                })
                .items_center()
                .justify_center()
                .child(upload_icon()),
        )
        .child(
            view()
                .flex_col()
                .items_center()
                .gap_1()
                .child(
                    text(move || {
                        if dragging_over.get() {
                            SharedString::from("松开鼠标即可添加")
                        } else {
                            SharedString::from("将文件或文件夹拖放到此处")
                        }
                    })
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(move || {
                        if dragging_over.get() {
                            theme().primary
                        } else {
                            theme().foreground
                        }
                    }),
                )
                .child(
                    text("或按 Ctrl/Cmd + V 直接粘贴链接")
                        .text_xs()
                        .text_color(move || theme().muted_foreground),
                ),
        );

    let quick_bar = view()
        .w_full()
        .flex_row()
        .items_center()
        .gap_1p5()
        .child(
            input()
                .flex_1()
                .h(px(32.0))
                .px_2p5()
                .rounded(px(6.0))
                .bg(move || theme().card)
                .border_1()
                .border_color(move || theme().border)
                .placeholder("输入或粘贴链接 / 路径，回车添加...")
                .placeholder_color(|| color(theme().muted_foreground))
                .caret_color(|| color(theme().primary))
                .submit_behavior(SubmitBehavior::Submit)
                .value(manual_input)
                .on_change(move |value: &str| {
                    manual_input.set(value.to_owned());
                })
                .on_submit(move |value: &str| {
                    submit_manual_input(value);
                })
                .text_size(px(12.0))
                .text_color(move || theme().foreground),
        )
        .child(
            button()
                .on_press(move || {
                    let val = manual_input.get_untracked();
                    submit_manual_input(&val);
                })
                .accessibility_label("添加入口")
                .h(px(32.0))
                .px_3()
                .rounded(px(6.0))
                .bg(move || theme().primary)
                .items_center()
                .justify_center()
                .transition_colors()
                .transition_transform()
                .hover(|s| s.opacity(0.9))
                .active(|s| s.scale(0.97).opacity(0.85))
                .focus_visible(|s| s.outline(px(2.0)).outline_color(move || theme().ring))
                .child(
                    text("添加")
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(move || theme().primary_foreground),
                ),
        )
        .child(picker_btn("文件夹", Box::new(pick_folders)))
        .child(picker_btn("文件", Box::new(pick_files)));

    let add_section = view()
        .w_full()
        .flex_col()
        .gap_2p5()
        .child(drop_zone)
        .child(quick_bar)
        .child(when(
            move || status_message.get().is_some(),
            move || {
                text(move || {
                    status_message
                        .get()
                        .map(|(msg, _)| SharedString::from(msg))
                        .unwrap_or_default()
                })
                .px_1()
                .text_xs()
                .text_color(move || {
                    let is_err = status_message.get().is_some_and(|(_, err)| err);
                    if is_err {
                        theme().destructive
                    } else {
                        theme().muted_foreground
                    }
                })
            },
        ));

    let list_section = view()
        .w_full()
        .flex_col()
        .gap_2()
        .child(
            view()
                .w_full()
                .px_1()
                .flex_row()
                .items_center()
                .justify_between()
                .child(
                    text("已添加")
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(move || theme().muted_foreground),
                )
                .child(
                    text(move || {
                        let count = entries.with(Vec::len);
                        if count == 0 {
                            SharedString::from("")
                        } else {
                            SharedString::from(format!("{count} 项"))
                        }
                    })
                    .text_xs()
                    .text_color(move || theme().muted_foreground),
                ),
        )
        .child(dynamic(move || {
            let items = entries.get();
            if items.is_empty() {
                return view()
                    .w_full()
                    .py_6()
                    .items_center()
                    .justify_center()
                    .child(
                        text("暂无快捷入口，拖入文件或粘贴链接即可开始")
                            .text_xs()
                            .text_color(move || theme().muted_foreground),
                    )
                    .into_element();
            }

            let total = items.len();
            let rows = items
                .into_iter()
                .enumerate()
                .map(|(idx, item)| {
                    let has_divider = idx + 1 < total;
                    quick_entry_row(entries, item, editing_id, editing_name, has_divider)
                        .into_element()
                })
                .collect::<Vec<_>>();
            settings_card(rows).into_element()
        }));

    view()
        .w_full()
        .flex_col()
        .gap_5()
        .on_file_drag_enter(move || {
            dragging_over.set(true);
        })
        .on_file_drag_leave(move || {
            dragging_over.set(false);
        })
        .on_file_drop(move |event: &nsh_core::element::FileDropEvent| {
            dragging_over.set(false);
            let result = quick_entries::add_dropped_uris(entries, &event.uris);
            set_feedback(result, "未检测到有效的文件或文件夹");
        })
        .child(add_section)
        .child(list_section)
}

/// 单条快捷入口设置行，支持内联重命名与删除。
fn quick_entry_row(
    entries: Signal<Vec<QuickEntry>>,
    item: QuickEntry,
    editing_id: Signal<Option<String>>,
    editing_name: Signal<String>,
    has_divider: bool,
) -> impl IntoElement {
    let entry_id = item.id.clone();
    let entry_id_view = item.id.clone();
    let entry_id_edit = item.id.clone();
    let entry_id_input = item.id.clone();
    let entry_id_save = item.id.clone();
    let entry_id_blur = item.id.clone();
    let entry_id_delete = item.id.clone();
    let initial_name = item.name.clone();
    let display_name = item.name.clone();
    let kind_label = item.kind.label();
    let target_text = item.target.clone();
    let kind = item.kind;

    let icon_badge = view()
        .size(px(32.0))
        .rounded(px(8.0))
        .bg(move || match kind {
            QuickEntryKind::Folder | QuickEntryKind::Link => theme().primary.opacity(0.12),
            QuickEntryKind::File => theme().muted.opacity(0.8),
        })
        .items_center()
        .justify_center()
        .child(match kind {
            QuickEntryKind::Folder => folder_icon(16.0).into_element(),
            QuickEntryKind::File => file_icon(16.0).into_element(),
            QuickEntryKind::Link => link_icon(16.0).into_element(),
        });

    let name_block = view()
        .flex_1()
        .min_w(px(0.0))
        .flex_col()
        .gap_0p5()
        .child(when(
            move || editing_id.with(|current| current.as_deref() == Some(entry_id.as_str())),
            move || {
            let save_id = entry_id_save.clone();
            let blur_id = entry_id_blur.clone();
            input()
                .auto_focus(true)
                .h(px(26.0))
                .px_2()
                .rounded(px(5.0))
                .bg(move || theme().background)
                .border_1()
                .border_color(move || theme().primary)
                .caret_color(|| color(theme().primary))
                .submit_behavior(SubmitBehavior::Submit)
                .value(editing_name)
                .on_change(move |v: &str| editing_name.set(v.to_owned()))
                .on_submit(move |v: &str| {
                    quick_entries::rename_entry(entries, &save_id, v);
                    editing_id.set(None);
                })
                .on_blur(move || {
                    if editing_id.with_untracked(|c| c.as_deref() == Some(blur_id.as_str())) {
                        let draft = editing_name.get_untracked();
                        quick_entries::rename_entry(entries, &blur_id, &draft);
                        editing_id.set(None);
                    }
                })
                .on_key_press(move |key: &str| {
                    if key == "Escape" {
                        editing_id.set(None);
                    }
                })
                .text_size(px(13.0))
                .text_color(move || theme().foreground)
        }))
        .child(when(
            move || editing_id.with(|current| current.as_deref() != Some(entry_id_view.as_str())),
            move || {
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .min_w(px(0.0))
                .child(
                    text(display_name.clone())
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .number_of_lines(1)
                        .text_color(move || theme().foreground),
                )
                .child(
                    view()
                        .px_1p5()
                        .py_0p5()
                        .rounded(px(4.0))
                        .bg(move || theme().muted.opacity(0.85))
                        .child(
                            text(kind_label)
                                .text_size(px(10.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(move || theme().muted_foreground),
                        ),
                )
        }))
        .child(
            text(target_text)
                .text_xs()
                .number_of_lines(1)
                .text_color(move || theme().muted_foreground),
        );

    let actions = view()
        .flex_row()
        .items_center()
        .gap_1()
        .child(
            button()
                .on_press(move || {
                    let is_same = editing_id
                        .with_untracked(|c| c.as_deref() == Some(entry_id_edit.as_str()));
                    if is_same {
                        let draft = editing_name.get_untracked();
                        quick_entries::rename_entry(entries, &entry_id_input, &draft);
                        editing_id.set(None);
                    } else {
                        editing_name.set(initial_name.clone());
                        editing_id.set(Some(entry_id_edit.clone()));
                    }
                })
                .accessibility_label("重命名")
                .size(px(28.0))
                .rounded(px(6.0))
                .items_center()
                .justify_center()
                .transition_colors()
                .hover(|s| s.bg(move || theme().accent.opacity(0.6)))
                .active(|s| s.opacity(0.8))
                .focus_visible(|s| s.outline(px(2.0)).outline_color(move || theme().ring))
                .child(edit_icon()),
        )
        .child(
            button()
                .on_press(move || {
                    if editing_id
                        .with_untracked(|c| c.as_deref() == Some(entry_id_delete.as_str()))
                    {
                        editing_id.set(None);
                    }
                    quick_entries::remove_entry(entries, &entry_id_delete);
                })
                .accessibility_label("删除入口")
                .size(px(28.0))
                .rounded(px(6.0))
                .items_center()
                .justify_center()
                .transition_colors()
                .hover(|s| s.bg(move || theme().destructive.opacity(0.15)))
                .active(|s| s.opacity(0.8))
                .focus_visible(|s| s.outline(px(2.0)).outline_color(move || theme().ring))
                .child(trash_icon()),
        );

    view()
        .w_full()
        .min_h(px(56.0))
        .px_4()
        .py_2p5()
        .flex_row()
        .items_center()
        .gap_3()
        .transition_colors()
        .hover(|s| s.bg(move || theme().accent.opacity(0.25)))
        .style_when(
            move || has_divider,
            |s| s.border_b_1().border_color(move || theme().border),
        )
        .child(icon_badge)
        .child(name_block)
        .child(actions)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ShortcutFilter {
    All,
    Extensions,
    Commands,
    QuickEntries,
    Apps,
}

impl ShortcutFilter {
    const ALL: &'static [ShortcutFilter] = &[
        ShortcutFilter::All,
        ShortcutFilter::Extensions,
        ShortcutFilter::Commands,
        ShortcutFilter::QuickEntries,
        ShortcutFilter::Apps,
    ];

    const fn label(self) -> &'static str {
        match self {
            ShortcutFilter::All => "全部",
            ShortcutFilter::Extensions => "扩展",
            ShortcutFilter::Commands => "指令",
            ShortcutFilter::QuickEntries => "快捷入口",
            ShortcutFilter::Apps => "应用",
        }
    }

    fn matches(self, kind: EntryKind) -> bool {
        match self {
            ShortcutFilter::All => true,
            ShortcutFilter::Extensions => kind == EntryKind::Extension,
            ShortcutFilter::Commands => kind == EntryKind::Command,
            ShortcutFilter::QuickEntries => {
                matches!(kind, EntryKind::Folder | EntryKind::File | EntryKind::Link)
            }
            ShortcutFilter::Apps => kind == EntryKind::App,
        }
    }
}

/// 「快捷键」设置页面内容：统一管理所有应用、快捷入口、扩展与指令的全局快捷键与别名。
fn shortcuts_page<F1, F2>(
    state: GeneralSettingsState,
    on_update_entry_hotkey: F1,
    on_clear_entry_hotkey: F2,
) -> impl IntoElement
where
    F1: Fn(String, String) + Copy + 'static,
    F2: Fn(String) + Copy + 'static,
{
    let filter_query = signal(String::new());
    let active_filter = signal(ShortcutFilter::All);
    let only_bound = signal(false);
    let editing_alias_id = signal(None::<String>);
    let editing_alias_text = signal(String::new());
    let recording_entry_id = signal(None::<String>);

    let visible_entries = computed(move || {
        let query = filter_query.get();
        let filter = active_filter.get();
        let bound_only = only_bound.get();

        let mut combined = state.command_entries.get();
        combined.extend(
            state
                .quick_entries
                .with(|items| quick_entries::to_app_entries(items)),
        );
        state
            .all_apps
            .with(|apps| combined.extend(apps.iter().cloned()));

        let filtered = state
            .entry_bindings
            .with(|map| apps::filter_apps_with_bindings(&combined, &query, map));

        let mut matched: Vec<AppEntry> = state.entry_bindings.with(|map| {
            filtered
                .into_iter()
                .filter(|item| {
                    let has_binding = map.get(item.id.as_ref()).is_some();
                    filter.matches(item.kind) && (!bound_only || has_binding)
                })
                .collect()
        });

        // 未输入关键词时，将已绑定条目和扩展/指令/快捷入口排在前面。
        if query.trim().is_empty() {
            state.entry_bindings.with(|map| {
                matched.sort_by_key(|item| {
                    let has_binding = map.get(item.id.as_ref()).is_some();
                    let kind_rank = match item.kind {
                        EntryKind::Extension | EntryKind::Command => 0u8,
                        EntryKind::Folder | EntryKind::File | EntryKind::Link => 1u8,
                        EntryKind::App => 2u8,
                    };
                    (if has_binding { 0u8 } else { 1u8 }, kind_rank)
                });
            });
        }

        matched
    });

    let toolbar = view()
        .w_full()
        .flex_col()
        .gap_2p5()
        .child(
            input()
                .value(filter_query)
                .placeholder("搜索应用、扩展、指令或别名…")
                .h(px(34.0))
                .px_3()
                .rounded(px(8.0))
                .border_1()
                .border_color(move || theme().border)
                .bg(move || theme().card)
                .text_sm()
                .text_color(move || theme().foreground)
                .on_change(move |value: &str| {
                    filter_query.set(value.to_owned());
                }),
        )
        .child(
            view()
                .w_full()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    view()
                        .flex_row()
                        .flex_wrap()
                        .gap_1p5()
                        .children(ShortcutFilter::ALL.iter().copied().map(move |filter| {
                            button()
                                .h(px(26.0))
                                .px_2()
                                .rounded(px(6.0))
                                .border_1()
                                .border_color(move || {
                                    if active_filter.get() == filter {
                                        theme().primary
                                    } else {
                                        theme().border
                                    }
                                })
                                .bg(move || {
                                    if active_filter.get() == filter {
                                        theme().primary.opacity(0.12)
                                    } else {
                                        theme().card
                                    }
                                })
                                .items_center()
                                .justify_center()
                                .on_press(move || active_filter.set(filter))
                                .child(
                                    text(filter.label())
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(move || {
                                            if active_filter.get() == filter {
                                                theme().primary
                                            } else {
                                                theme().muted_foreground
                                            }
                                        }),
                                )
                        })),
                )
                .child(
                    button()
                        .flex_shrink_0()
                        .h(px(26.0))
                        .px_2p5()
                        .rounded(px(6.0))
                        .border_1()
                        .border_color(move || {
                            if only_bound.get() {
                                theme().primary
                            } else {
                                theme().border
                            }
                        })
                        .bg(move || {
                            if only_bound.get() {
                                theme().primary.opacity(0.12)
                            } else {
                                theme().card
                            }
                        })
                        .items_center()
                        .justify_center()
                        .on_press(move || only_bound.update(|v| *v = !*v))
                        .child(
                            text("仅看已绑定")
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(move || {
                                    if only_bound.get() {
                                        theme().primary
                                    } else {
                                        theme().muted_foreground
                                    }
                                }),
                        ),
                ),
        );

    let empty_view = || {
        view()
            .w_full()
            .py_8()
            .items_center()
            .justify_center()
            .child(
                text("没有匹配的条目")
                    .text_sm()
                    .text_color(move || theme().muted_foreground),
            )
    };

    let list_card = view()
        .flex_1()
        .min_h(px(0.0))
        .w_full()
        .bg(move || theme().card)
        .border_1()
        .border_color(move || theme().border)
        .rounded(px(10.0))
        .overflow_hidden()
        .child(
            list(
                move || visible_entries.with(Vec::len),
                move |at| {
                    let entry = visible_entries
                        .with_untracked(|items| items.get(at.index()).cloned())
                        .unwrap_or_else(|| AppEntry {
                            id: SharedString::default(),
                            name: SharedString::default(),
                            subtitle: SharedString::default(),
                            launch_target: String::new(),
                            keywords: Vec::new(),
                            icon: None,
                            kind: EntryKind::App,
                        });
                    let has_divider = at.index() + 1 < visible_entries.with_untracked(Vec::len);
                    shortcut_binding_row(
                        entry,
                        has_divider,
                        state.entry_bindings,
                        state.entry_hotkey_error,
                        editing_alias_id,
                        editing_alias_text,
                        recording_entry_id,
                        on_update_entry_hotkey,
                        on_clear_entry_hotkey,
                    )
                },
            )
            .keys(move || {
                visible_entries
                    .with(|items| items.iter().map(|a| a.id.clone()).collect::<Vec<_>>())
            })
            .estimated_item_size(px(56.0))
            .empty(empty_view())
            .flex_1(),
        );

    view()
        .flex_1()
        .min_h(px(0.0))
        .w_full()
        .flex_col()
        .gap_4()
        .child(toolbar)
        .child(when(
            move || state.entry_hotkey_error.get().is_some(),
            move || {
                text(move || {
                    SharedString::from(state.entry_hotkey_error.get().unwrap_or_default())
                })
                .px_1()
                .text_xs()
                .text_color(move || theme().destructive)
            },
        ))
        .child(
            view()
                .flex_1()
                .min_h(px(0.0))
                .w_full()
                .flex_col()
                .gap_2()
                .child(
                    view()
                        .w_full()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .child(section_title("快捷键与别名"))
                        .child(
                            text(move || {
                                let total = visible_entries.with(Vec::len);
                                SharedString::from(format!("共 {total} 项"))
                            })
                            .px_1()
                            .text_xs()
                            .text_color(move || theme().muted_foreground),
                        ),
                )
                .child(list_card),
        )
}

#[allow(clippy::too_many_arguments)]
fn shortcut_binding_row<F1, F2>(
    entry: AppEntry,
    has_divider: bool,
    entry_bindings: Signal<EntryBindings>,
    hotkey_error: Signal<Option<String>>,
    editing_alias_id: Signal<Option<String>>,
    editing_alias_text: Signal<String>,
    recording_entry_id: Signal<Option<String>>,
    on_update_entry_hotkey: F1,
    on_clear_entry_hotkey: F2,
) -> impl IntoElement
where
    F1: Fn(String, String) + Copy + 'static,
    F2: Fn(String) + Copy + 'static,
{
    let entry_id = entry.id.to_string();
    let kind = entry.kind;

    let has_app_icon = entry.icon.is_some();
    let icon_badge = view()
        .flex_shrink_0()
        .size(px(30.0))
        .rounded(px(7.0))
        .style_when(
            move || !has_app_icon,
            |s| {
                s.bg(move || match kind {
                    EntryKind::Extension
                    | EntryKind::Command
                    | EntryKind::Folder
                    | EntryKind::Link => theme().primary.opacity(0.12),
                    EntryKind::App | EntryKind::File => theme().muted.opacity(0.8),
                })
            },
        )
        .items_center()
        .justify_center()
        .child(if let Some(src) = entry.icon.clone() {
            image(src)
                .size(px(28.0))
                .rounded(px(6.0))
                .object_fit(ResizeMode::Contain)
                .into_element()
        } else {
            match kind {
                EntryKind::App => app_icon().into_element(),
                EntryKind::Folder => folder_icon(15.0).into_element(),
                EntryKind::File => file_icon(15.0).into_element(),
                EntryKind::Link => link_icon(15.0).into_element(),
                EntryKind::Extension => extension_icon(15.0).into_element(),
                EntryKind::Command => command_icon(15.0).into_element(),
            }
        });

    let trimmed_subtitle = entry.subtitle.trim();
    let show_subtitle = !trimmed_subtitle.is_empty() && trimmed_subtitle != kind.label();

    let mut info_block = view()
        .flex_1()
        .min_w(px(0.0))
        .overflow_hidden()
        .flex_col()
        .gap_0p5()
        .child(
            view()
                .w_full()
                .min_w(px(0.0))
                .overflow_hidden()
                .flex_row()
                .items_center()
                .gap_1p5()
                .child(
                    text(entry.name.clone())
                        .min_w(px(0.0))
                        .flex_shrink(1.0)
                        .number_of_lines(1)
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(move || theme().foreground)
                        .truncate(),
                )
                .child(
                    view()
                        .flex_shrink_0()
                        .px_1p5()
                        .py_0p5()
                        .rounded(px(4.0))
                        .bg(move || theme().muted.opacity(0.75))
                        .child(
                            text(kind.label())
                                .text_xs()
                                .text_color(move || theme().muted_foreground),
                        ),
                ),
        );
    if show_subtitle {
        info_block = info_block.child(
            text(entry.subtitle.clone())
                .min_w(px(0.0))
                .number_of_lines(1)
                .text_xs()
                .text_color(move || theme().muted_foreground)
                .truncate(),
        );
    }

    let tooltip_text = if matches!(
        kind,
        EntryKind::Folder | EntryKind::File | EntryKind::Link
    ) && !entry.launch_target.trim().is_empty()
        && entry.launch_target.trim() != entry.name.as_ref().trim()
    {
        SharedString::from(format!("{}\n{}", entry.name, entry.launch_target))
    } else if show_subtitle {
        SharedString::from(format!("{}\n{}", entry.name, entry.subtitle))
    } else {
        entry.name.clone()
    };

    let info_block = info_block.tooltip(
        tooltip()
            .delay(250.0)
            .px_2p5()
            .py_1p5()
            .rounded(px(6.0))
            .bg(move || theme().popover)
            .border_1()
            .border_color(move || theme().border)
            .child(
                text(tooltip_text)
                    .text_xs()
                    .text_color(move || theme().foreground),
            ),
    );

    let id_for_alias_check = entry_id.clone();
    let id_for_alias_not_editing = entry_id.clone();
    let id_for_alias_open = entry_id.clone();
    let id_for_alias_save = entry_id.clone();
    let id_for_alias_read = entry_id.clone();
    let id_for_alias_label = entry_id.clone();

    let commit_alias = move |target_id: &str| {
        let raw = editing_alias_text.get_untracked();
        entry_bindings.update(|map| {
            map.set_alias(target_id, Some(raw));
            bindings::save_bindings(map);
        });
        editing_alias_id.set(None);
    };

    let alias_editor = view()
        .flex_shrink_0()
        .flex_row()
        .items_center()
        .child(when(
            move || editing_alias_id.get().as_deref() == Some(id_for_alias_check.as_str()),
            move || {
                let save_id = id_for_alias_save.clone();
                let blur_id = id_for_alias_save.clone();
                input()
                    .auto_focus(true)
                    .value(editing_alias_text)
                    .placeholder("输入别名")
                    .w(px(72.0))
                    .h(px(28.0))
                    .px_2()
                    .rounded(px(6.0))
                    .border_1()
                    .border_color(move || theme().primary)
                    .bg(move || theme().background)
                    .submit_behavior(SubmitBehavior::Submit)
                    .text_xs()
                    .text_color(move || theme().foreground)
                    .on_change(move |v: &str| editing_alias_text.set(v.to_owned()))
                    .on_submit(move |_: &str| commit_alias(&save_id))
                    .on_blur(move || commit_alias(&blur_id))
                    .on_key_press(move |key: &str| {
                        if key == "Escape" {
                            editing_alias_id.set(None);
                        }
                    })
            },
        ))
        .child(when(
            move || editing_alias_id.get().as_deref() != Some(id_for_alias_not_editing.as_str()),
            move || {
                let open_id = id_for_alias_open.clone();
                let read_id = id_for_alias_read.clone();
                let label_id = id_for_alias_label.clone();
                let color_id = id_for_alias_label.clone();
                let check_id = id_for_alias_label.clone();
                button()
                    .h(px(28.0))
                    .w(px(72.0))
                    .px_2()
                    .rounded(px(6.0))
                    .border_1()
                    .border_color(move || theme().border)
                    .bg(move || {
                        let has_alias = entry_bindings
                            .with(|map| map.alias_of(&check_id).is_some());
                        if has_alias {
                            theme().primary.opacity(0.1)
                        } else {
                            theme().muted.opacity(0.4)
                        }
                    })
                    .items_center()
                    .justify_center()
                    .on_press(move || {
                        let current = entry_bindings
                            .with_untracked(|map| map.alias_of(&read_id).unwrap_or("").to_owned());
                        editing_alias_text.set(current);
                        editing_alias_id.set(Some(open_id.clone()));
                    })
                    .child(
                        text(move || {
                            let current = entry_bindings
                                .with(|map| map.alias_of(&label_id).map(str::to_owned));
                            match current {
                                Some(alias) => SharedString::from(format!("@{alias}")),
                                None => SharedString::from("+ 别名"),
                            }
                        })
                        .text_xs()
                        .text_color(move || {
                            let has_alias = entry_bindings
                                .with(|map| map.alias_of(&color_id).is_some());
                            if has_alias {
                                theme().primary
                            } else {
                                theme().muted_foreground
                            }
                        }),
                    )
            },
        ));

    let id_for_hotkey_signal = entry_id.clone();
    let hotkey_signal = signal(
        entry_bindings.with_untracked(|map| map.hotkey_of(&id_for_hotkey_signal).unwrap_or("").to_owned()),
    );
    let id_for_hotkey_sync = entry_id.clone();
    effect(move || {
        let latest = entry_bindings
            .with(|map| map.hotkey_of(&id_for_hotkey_sync).unwrap_or("").to_owned());
        hotkey_signal.set(latest);
    });

    let id_for_recording = entry_id.clone();
    let row_recording = signal(false);
    effect(move || {
        let is_active = recording_entry_id.get().as_deref() == Some(id_for_recording.as_str());
        if row_recording.get_untracked() != is_active {
            row_recording.set(is_active);
        }
    });
    let id_for_recording_set = entry_id.clone();
    effect(move || {
        let local_rec = row_recording.get();
        if local_rec {
            recording_entry_id.set(Some(id_for_recording_set.clone()));
        } else if recording_entry_id.get_untracked().as_deref() == Some(id_for_recording_set.as_str()) {
            recording_entry_id.set(None);
        }
    });

    let id_for_update = signal(entry_id.clone());
    let id_for_clear = signal(entry_id.clone());

    let hotkey_controls = view()
        .flex_shrink_0()
        .flex_row()
        .items_center()
        .child(clearable_shortcut_recorder(
            hotkey_signal,
            row_recording,
            hotkey_error,
            move |new_shortcut| {
                on_update_entry_hotkey(id_for_update.get_untracked(), new_shortcut);
            },
            move || {
                on_clear_entry_hotkey(id_for_clear.get_untracked());
            },
        ));

    view()
        .w_full()
        .min_h(px(56.0))
        .px_4()
        .py_2p5()
        .flex_row()
        .items_center()
        .gap_3()
        .transition_colors()
        .hover(|s| s.bg(move || theme().accent.opacity(0.25)))
        .style_when(
            move || has_divider,
            |s| s.border_b_1().border_color(move || theme().border),
        )
        .child(icon_badge)
        .child(info_block)
        .child(alias_editor)
        .child(hotkey_controls)
}

/// 「关于」页面内容。
fn about_page() -> impl IntoElement {
    let version = concat!("v", env!("CARGO_PKG_VERSION"));

    view()
        .w_full()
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
