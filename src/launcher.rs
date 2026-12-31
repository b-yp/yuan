//! Launcher popup window, search panel, and background application indexing.

use std::collections::HashMap;

use nsh_base::{input, theme};
use nsh_core::desktop::{WindowAttributes, WindowKind, WindowPosition};
use nsh_core::element::ImageSrc;
use nsh_core::element::desktop::{current_window, window as app_window};
use nsh_core::prelude::*;

use crate::apps::{self, AppEntry};
use crate::bindings::EntryBindings;
use crate::calculator;
use crate::commands::CommandRegistry;
use crate::quick_entries::{self, QuickEntry};
use crate::ui::{app_row, calculator_ext_icon, logo_button, search_icon, status_bar_with_update};
use crate::updater::UpdateState;

/// Spawns background application scanning followed by asynchronous icon loading.
pub fn load_apps_async(all_apps: Signal<Vec<AppEntry>>, loading: Signal<bool>) {
    #[cfg(not(target_arch = "wasm32"))]
    spawn(async move {
        if let Ok(scanned) = blocking(apps::scan_installed_apps).await {
            let mut targets: Vec<String> = scanned
                .iter()
                .map(|app| app.launch_target.clone())
                .collect();
            all_apps.set(scanned);
            loading.set(false);

            const FIRST_BATCH: usize = 16;
            let rest = if targets.len() > FIRST_BATCH {
                targets.split_off(FIRST_BATCH)
            } else {
                Vec::new()
            };

            for batch in [targets, rest] {
                if batch.is_empty() {
                    continue;
                }
                if let Ok(icons) = blocking(move || apps::load_app_icons(batch)).await {
                    let icon_map: HashMap<String, ImageSrc> = icons.into_iter().collect();
                    all_apps.update(|items| {
                        for item in items.iter_mut() {
                            if let Some(src) = icon_map.get(&item.launch_target) {
                                item.icon = Some(src.clone());
                            }
                        }
                    });
                }
            }
        } else {
            loading.set(false);
        }
    });
}

/// Launcher popup window wrapping [`launcher_panel`].
#[allow(clippy::too_many_arguments)]
pub fn launcher_window<F1, F2, F3, F4>(
    open: Signal<bool>,
    all_apps: Signal<Vec<AppEntry>>,
    quick_entries: Signal<Vec<QuickEntry>>,
    command_entries: Signal<Vec<AppEntry>>,
    command_registry: Signal<CommandRegistry>,
    bindings: Signal<EntryBindings>,
    loading: Signal<bool>,
    query: Signal<String>,
    window_opacity: Signal<f32>,
    update: UpdateState,
    on_close: F1,
    on_launch: F2,
    on_open_settings: F3,
    on_open_updates: F4,
) -> impl IntoElement
where
    F1: Fn() + Copy + 'static,
    F2: Fn(&AppEntry) + Copy + 'static,
    F3: Fn() + Copy + 'static,
    F4: Fn() + Copy + 'static,
{
    let mut attrs = WindowAttributes::default();
    attrs.transparent = Some(true);

    app_window()
        .id("launcher")
        .kind(WindowKind::Popup)
        .attributes(attrs)
        .default_size(size(px(640.0), px(420.0)))
        .default_position(WindowPosition::Center)
        .open(open)
        .on_open_change(move |change| open.set(change.open))
        .content(move || {
            current_window().focus();
            launcher_panel(
                all_apps,
                quick_entries,
                command_entries,
                command_registry,
                bindings,
                loading,
                query,
                window_opacity,
                update,
                on_close,
                on_launch,
                on_open_settings,
                on_open_updates,
            )
        })
}

/// Launcher panel: search input + virtualized filtered application & quick entry list.
#[allow(clippy::too_many_arguments)]
pub fn launcher_panel<F1, F2, F3, F4>(
    all_apps: Signal<Vec<AppEntry>>,
    quick_entries: Signal<Vec<QuickEntry>>,
    command_entries: Signal<Vec<AppEntry>>,
    command_registry: Signal<CommandRegistry>,
    bindings: Signal<EntryBindings>,
    loading: Signal<bool>,
    query: Signal<String>,
    window_opacity: Signal<f32>,
    update: UpdateState,
    on_close: F1,
    on_launch: F2,
    on_open_settings: F3,
    on_open_updates: F4,
) -> impl IntoElement
where
    F1: Fn() + Copy + 'static,
    F2: Fn(&AppEntry) + Copy + 'static,
    F3: Fn() + Copy + 'static,
    F4: Fn() + Copy + 'static,
{
    let selected_index = signal(0usize);
    let composing = signal(false);
    let list_ref = element_ref();

    let calc_result = computed(move || {
        let _ = calculator::track_rates_version();
        calculator::evaluate(&query.get())
    });

    let filtered_apps = computed(move || {
        let q = query.get();
        let mut combined = command_entries.get();
        combined.extend(quick_entries.with(|items| quick_entries::to_app_entries(items)));
        all_apps.with(|list| combined.extend(list.iter().cloned()));
        bindings.with(|map| apps::filter_apps_with_bindings(&combined, &q, map))
    });

    let move_selection = move |delta: isize| {
        let count = filtered_apps.with(Vec::len);
        if count == 0 {
            selected_index.set(0);
            return;
        }
        let current = selected_index.get_untracked().min(count - 1);
        let next = if delta < 0 {
            current.saturating_sub(delta.unsigned_abs())
        } else {
            (current + delta as usize).min(count - 1)
        };
        selected_index.set(next);
        list_ref.scroll_to_index(next as u32, percentage(0.5), px(0.0), true);
    };

    let nav_options = KeyOptions {
        when: nsh_core::keymap::When::Always,
        repeat: true,
        for_focus: true,
        ..Default::default()
    };
    on_key_with("down", nav_options.clone(), move |_| move_selection(1));
    on_key_with("up", nav_options, move |_| move_selection(-1));

    let submit_current = move |value: &str| {
        if let Some(res) = calculator::evaluate(value) {
            calculator::copy_result(&res.copy_text());
            on_close();
            return;
        }

        let matched = command_registry.with_untracked(|reg| {
            reg.match_command_prefix(value)
                .map(|(desc, arg)| (desc.id.clone(), arg))
        });
        if let Some((entry_id, arg)) = matched {
            if command_registry.with_untracked(|reg| reg.execute(&entry_id, arg)) {
                on_close();
                return;
            }
        }

        let target_app = filtered_apps.with(|items| {
            if items.is_empty() {
                None
            } else {
                let idx = selected_index.get_untracked().min(items.len() - 1);
                Some(items[idx].clone())
            }
        });
        if let Some(app) = target_app {
            on_launch(&app);
        }
    };

    let empty_view = move || {
        let label = move || {
            if calc_result.with(Option::is_some) {
                SharedString::from("")
            } else if loading.get() {
                SharedString::from("正在扫描已安装应用…")
            } else if query.with(|q| q.trim().is_empty()) {
                SharedString::from("暂无可用应用")
            } else {
                SharedString::from("未找到匹配的应用")
            }
        };
        view()
            .flex_1()
            .py_8()
            .items_center()
            .justify_center()
            .child(
                text(label)
                    .text_sm()
                    .text_color(move || theme().muted_foreground),
            )
    };

    // 将 Windows 磨砂背景独立为底层视图，使系统模糊层的不透明度也能随 window_opacity 同步调节。
    let backdrop_layer = view()
        .absolute()
        .inset_0()
        .rounded(px(12.0))
        .windows_backdrop(nsh_core::WindowsBackdrop::default())
        .opacity(move || window_opacity.get());

    view()
        .relative()
        .flex_1()
        .bg(move || theme().popover.opacity(window_opacity.get()))
        .border_1()
        .border_color(move || theme().border)
        .rounded(px(12.0))
        .flex_col()
        .child(backdrop_layer)
        .on_key_down(move |event: &nsh_core::KeyEvent| {
            if event.key == "Escape" {
                on_close();
            }
        })
        .child(
            view()
                .h(px(56.0))
                .px_4()
                .flex_row()
                .items_center()
                .gap_3()
                .child(search_icon())
                .child(
                    input()
                        .flex_1()
                        .auto_focus(true)
                        .placeholder("输入应用、文件夹、文件或链接筛选...")
                        .placeholder_color(|| color(theme().muted_foreground))
                        .caret_color(|| color(theme().primary))
                        .submit_behavior(SubmitBehavior::Submit)
                        .value(query)
                        .on_composition_change(move |event: &Composition| {
                            composing.set(event.composing);
                        })
                        .on_change(move |value: &str| {
                            query.set(value.to_owned());
                            if !composing.get_untracked() {
                                selected_index.set(0);
                            }
                        })
                        .on_submit(move |value: &str| {
                            submit_current(value);
                        })
                        .on_key_press(move |key: &str| {
                            if key == "Escape" {
                                on_close();
                            }
                        })
                        .text_size(px(18.0))
                        .text_color(move || theme().foreground)
                        .w_full(),
                )
                .child(logo_button(32.0, "打开设置", on_open_settings)),
        )
        .child(view().h(px(1.0)).w_full().bg(move || theme().border))
        .child(when(
            move || calc_result.with(Option::is_some),
            move || {
                let expr_text = move || {
                    calc_result
                        .with(|r| r.as_ref().map(|c| SharedString::from(c.expr.clone())))
                        .unwrap_or_default()
                };
                let value_text = move || {
                    calc_result
                        .with(|r| r.as_ref().map(|c| SharedString::from(c.display_text())))
                        .unwrap_or_default()
                };
                nsh_base::button()
                    .accessibility_label("复制计算结果")
                    .mx_2()
                    .mt_2()
                    .px_4()
                    .py_3()
                    .rounded(px(10.0))
                    .bg(move || theme().accent.opacity(0.65))
                    .border_1()
                    .border_color(move || theme().primary.opacity(0.35))
                    .hover(|s| s.bg(move || theme().accent.opacity(0.9)))
                    .active(|s| s.opacity(0.85))
                    .on_press(move || {
                        if let Some(res) = calc_result.get_untracked() {
                            calculator::copy_result(&res.copy_text());
                            on_close();
                        }
                    })
                    .child(
                        view()
                            .w_full()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap_3()
                            .child(
                                view()
                                    .flex_row()
                                    .items_center()
                                    .gap_3()
                                    .min_w(px(0.0))
                                    .flex_1()
                                    .child(calculator_ext_icon(28.0))
                                    .child(
                                        view()
                                            .flex_col()
                                            .min_w(px(0.0))
                                            .gap(px(2.0))
                                            .child(
                                                text(expr_text)
                                                    .text_sm()
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(move || theme().foreground)
                                                    .number_of_lines(1),
                                            )
                                            .child(
                                                text("Calculator · 回车复制结果")
                                                    .text_xs()
                                                    .text_color(move || theme().muted_foreground),
                                            ),
                                    ),
                            )
                            .child(
                                view()
                                    .flex_row()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        text("=")
                                            .text_lg()
                                            .text_color(move || theme().muted_foreground),
                                    )
                                    .child(
                                        text(value_text)
                                            .text_2xl()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(move || theme().foreground),
                                    ),
                            ),
                    )
            },
        ))
        .child(
            view()
                .flex_1()
                .min_h(px(0.0))
                .p_2()
                .child(
                    list(
                        move || filtered_apps.with(Vec::len),
                        move |at| {
                            let entry = computed(move || {
                                filtered_apps.with(|items| items.get(at.index()).cloned())
                            });
                            app_row(
                                move || {
                                    entry.with(|e| {
                                        e.as_ref().map(|a| a.name.clone()).unwrap_or_default()
                                    })
                                },
                                move || {
                                    entry.with(|e| {
                                        e.as_ref().map(|a| a.subtitle.clone()).unwrap_or_default()
                                    })
                                },
                                move || entry.with(|e| e.as_ref().and_then(|a| a.icon.clone())),
                                move || {
                                    entry.with(|e| e.as_ref().map(|a| a.kind).unwrap_or_default())
                                },
                                move || selected_index.get() == at.index(),
                                move || {
                                    if let Some(app) = entry.get_untracked() {
                                        on_launch(&app);
                                    }
                                },
                            )
                        },
                    )
                    .keys(move || {
                        filtered_apps
                            .with(|items| items.iter().map(|a| a.id.clone()).collect::<Vec<_>>())
                    })
                    .estimated_item_size(px(44.0))
                    .row_gap(px(2.0))
                    .empty(empty_view())
                    .element_ref(&list_ref)
                    .flex_1(),
                ),
        )
        .child(status_bar_with_update(
            move || {
                if loading.get() {
                    SharedString::from("正在扫描应用…")
                } else {
                    let count = filtered_apps.with(Vec::len);
                    let has_calc = calc_result.with(Option::is_some);
                    let has_query = query.with(|q| !q.trim().is_empty());
                    if has_calc {
                        if count == 0 {
                            SharedString::from("计算结果")
                        } else {
                            SharedString::from(format!("计算结果 · 匹配 {count} 个项目"))
                        }
                    } else if has_query {
                        if count == 0 {
                            SharedString::from("无匹配结果")
                        } else {
                            SharedString::from(format!("匹配 {count} 个结果"))
                        }
                    } else {
                        SharedString::from(format!("共 {count} 个项目"))
                    }
                }
            },
            move || {
                if calc_result.with(Option::is_some) {
                    return SharedString::from("复制结果");
                }
                let hint = query.with(|q| {
                    command_registry.with_untracked(|reg| {
                        reg.match_command_prefix(q)
                            .map(|(desc, _)| SharedString::from(desc.action_hint.clone()))
                    })
                });
                hint.unwrap_or_else(|| SharedString::from("打开"))
            },
            move || update.phase.with(updater_badge_label),
            on_open_updates,
        ))
}

fn updater_badge_label(phase: &crate::updater::UpdatePhase) -> Option<SharedString> {
    phase.badge_label()
}
