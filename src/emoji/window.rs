//! Emoji 独立弹窗窗口（Raycast 风格，基于 `nsh_base::emoji_picker` 与主题 Token 构建）。

use std::rc::Rc;

use nsh_base::{
    EmojiEntry, EmojiGroupId, EmojiGroupLabels, EmojiPickerEvent, EmojiSkinTone, button,
    emoji_picker, theme,
};
use nsh_core::desktop::{WindowAttributes, WindowKind, WindowPosition};
use nsh_core::element::desktop::{WindowRef, current_window, window as app_window};
use nsh_core::prelude::*;

use crate::ui::{app_icon, check_icon, chevron_down_icon, keycap, search_icon, smile_icon};

/// 分类筛选下拉选项。
const CATEGORY_OPTIONS: [(Option<EmojiGroupId>, &str); 11] = [
    (None, "All Categories"),
    (Some(EmojiGroupId::Recent), "Recently Used"),
    (Some(EmojiGroupId::SmileysEmotion), "Smileys & Emotion"),
    (Some(EmojiGroupId::PeopleBody), "People & Body"),
    (Some(EmojiGroupId::AnimalsNature), "Animals & Nature"),
    (Some(EmojiGroupId::FoodDrink), "Food & Drink"),
    (Some(EmojiGroupId::TravelPlaces), "Travel & Places"),
    (Some(EmojiGroupId::Activities), "Activities"),
    (Some(EmojiGroupId::Objects), "Objects"),
    (Some(EmojiGroupId::Symbols), "Symbols"),
    (Some(EmojiGroupId::Flags), "Flags"),
];

fn category_label(cat: Option<EmojiGroupId>) -> &'static str {
    CATEGORY_OPTIONS
        .iter()
        .find(|(id, _)| *id == cat)
        .map(|(_, label)| *label)
        .unwrap_or("All Categories")
}

fn group_labels() -> EmojiGroupLabels {
    let mut labels = EmojiGroupLabels::default();
    for (cat, label) in CATEGORY_OPTIONS {
        let Some(id) = cat else { continue };
        let value = Some(SharedString::from(label));
        match id {
            EmojiGroupId::Recent => labels.recent = value,
            EmojiGroupId::SmileysEmotion => labels.smileys_emotion = value,
            EmojiGroupId::PeopleBody => labels.people_body = value,
            EmojiGroupId::AnimalsNature => labels.animals_nature = value,
            EmojiGroupId::FoodDrink => labels.food_drink = value,
            EmojiGroupId::TravelPlaces => labels.travel_places = value,
            EmojiGroupId::Activities => labels.activities = value,
            EmojiGroupId::Objects => labels.objects = value,
            EmojiGroupId::Symbols => labels.symbols = value,
            EmojiGroupId::Flags => labels.flags = value,
        }
    }
    labels
}

/// 紧凑文本键帽提示组件（复用 `ui::keycap`）。
fn text_keycap(label: &'static str) -> impl IntoElement {
    keycap(
        text(label)
            .text_size(px(11.0))
            .font_weight(FontWeight::MEDIUM)
            .text_color(move || theme().foreground.opacity(0.85)),
        label.len() > 1,
    )
}

/// 构建独立 Emoji 选择器弹窗窗口（Raycast 风格：单行搜索栏 + 右侧分类下拉 + 8 列卡片网格 + 底部状态栏）。
pub fn emoji_window(
    open: Signal<bool>,
    window_ref: Signal<Option<WindowRef>>,
    query: Signal<SharedString>,
    recent: Signal<Vec<SharedString>>,
    skin_tone: Signal<EmojiSkinTone>,
    on_close: Rc<dyn Fn()>,
    on_select: Rc<dyn Fn(SharedString, SharedString)>,
) -> impl IntoElement {
    let mut attrs = WindowAttributes::default();
    attrs.transparent = Some(true);

    app_window()
        .id("emoji")
        .kind(WindowKind::Popup)
        .attributes(attrs)
        .default_size(size(px(720.0), px(480.0)))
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

            let selected_category = signal(None::<EmojiGroupId>);
            let filter_open = signal(false);
            let highlighted = signal(None::<EmojiEntry>);
            // 仅在搜索词空/非空状态切换时更新 groups，避免每次按键重算并重建分组。
            let is_searching = computed(move || !query.with(|q| q.trim().is_empty()));
            let on_select = Rc::clone(&on_select);

            // 搜索栏右侧的分类下拉按钮（对齐 Raycast 的 All Categories ▾）
            let category_trigger = button()
                .on_press(move || {
                    filter_open.update(|v| *v = !*v);
                })
                .accessibility_label("选择分类")
                .h(px(30.0))
                .px_2p5()
                .rounded(px(7.0))
                .border_1()
                .border_color(move || {
                    if filter_open.get() {
                        theme().ring
                    } else {
                        theme().border
                    }
                })
                .bg(move || {
                    if filter_open.get() {
                        theme().accent.opacity(0.6)
                    } else {
                        theme().muted.opacity(0.45)
                    }
                })
                .flex_row()
                .items_center()
                .gap_1p5()
                .transition_colors()
                .hover(|s| s.bg(move || theme().accent.opacity(0.75)))
                .active(|s| s.opacity(0.85))
                .focus_visible(|s| s.outline(px(2.0)).outline_color(move || theme().ring))
                .child(app_icon().size(px(13.0)))
                .child(
                    text(move || SharedString::from(category_label(selected_category.get())))
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(move || theme().foreground),
                )
                .child(chevron_down_icon(13.0));

            // 分类下拉菜单浮层（复用 clipboard 窗口的浮层交互模式）
            let category_menu = when(
                move || filter_open.get(),
                move || {
                    view()
                        .absolute()
                        .inset_0()
                        .child(
                            button()
                                .absolute()
                                .inset_0()
                                .on_press(move || filter_open.set(false)),
                        )
                        .child(
                            view()
                                .absolute()
                                .top(px(50.0))
                                .right(px(16.0))
                                .w(px(192.0))
                                .p_1()
                                .rounded(px(9.0))
                                .bg(move || theme().popover)
                                .border_1()
                                .border_color(move || theme().border)
                                .flex_col()
                                .gap(px(2.0))
                                .children(CATEGORY_OPTIONS.into_iter().map(|(cat, label)| {
                                    let is_active = move || selected_category.get() == cat;
                                    button()
                                        .on_press(move || {
                                            selected_category.set(cat);
                                            filter_open.set(false);
                                        })
                                        .h(px(30.0))
                                        .w_full()
                                        .px_2p5()
                                        .rounded(px(6.0))
                                        .flex_row()
                                        .items_center()
                                        .justify_between()
                                        .transition_colors()
                                        .hover(|s| s.bg(move || theme().accent.opacity(0.65)))
                                        .style_when(is_active, |s| {
                                            s.bg(move || theme().accent.opacity(0.45))
                                        })
                                        .child(
                                            text(label)
                                                .text_xs()
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(move || theme().foreground),
                                        )
                                        .child(when(is_active, || check_icon(13.0)))
                                })),
                        )
                },
            );

            // 底部状态栏（对齐 Raycast：左预览名称，右 Paste [↵]）
            let footer = view()
                .w_full()
                .flex_col()
                .child(view().h(px(1.0)).w_full().bg(move || theme().border))
                .child(
                    view()
                        .h(px(38.0))
                        .px_4()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap_3()
                        .child(
                            view()
                                .flex_1()
                                .min_w(px(0.0))
                                .flex_row()
                                .items_center()
                                .gap_2()
                                .child(smile_icon(16.0))
                                .child(
                                    text(move || match highlighted.get() {
                                        Some(entry) => SharedString::from(format!(
                                            "Search Emoji & Symbols – {}",
                                            entry.label
                                        )),
                                        None => SharedString::from("Search Emoji & Symbols"),
                                    })
                                    .text_xs()
                                    .truncate()
                                    .text_color(move || theme().muted_foreground),
                                ),
                        )
                        .child(
                            view()
                                .flex_row()
                                .items_center()
                                .gap_3()
                                .child(
                                    view()
                                        .flex_row()
                                        .items_center()
                                        .gap_1p5()
                                        .child(
                                            text("Paste")
                                                .text_xs()
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(move || theme().foreground),
                                        )
                                        .child(text_keycap("↵")),
                                )
                                .child(view().h(px(14.0)).w(px(1.0)).bg(move || theme().border))
                                .child(
                                    view()
                                        .flex_row()
                                        .items_center()
                                        .gap_1p5()
                                        .child(
                                            text("Close")
                                                .text_xs()
                                                .text_color(move || theme().muted_foreground),
                                        )
                                        .child(text_keycap("Esc")),
                                ),
                        ),
                );

            let empty = view()
                .flex_1()
                .py(px(56.0))
                .items_center()
                .justify_center()
                .child(
                    text("No emojis found")
                        .text_sm()
                        .text_color(move || theme().muted_foreground),
                );

            let on_close_cancel = Rc::clone(&on_close);
            view()
                .relative()
                .flex_1()
                .w_full()
                .h_full()
                .flex_col()
                .rounded(px(12.0))
                .overflow_hidden()
                .bg(move || theme().popover)
                .border_1()
                .border_color(move || theme().border)
                .on_key_down(move |event: &nsh_core::KeyEvent| {
                    // 下拉菜单展开时按 Escape 优先收起菜单，避免先清空搜索词。
                    if event.key == "Escape" && filter_open.get_untracked() {
                        filter_open.set(false);
                    }
                })
                .child(
                    emoji_picker()
                        .flex_1()
                        .w_full()
                        .h_full()
                        .columns(8)
                        .query(move || Some(query.get()))
                        .skin_tone(move || skin_tone.get())
                        .recent(move || recent.get())
                        .groups(move || {
                            // 搜索时始终覆盖全部分组，未搜索时按所选分类筛选。
                            if is_searching.get() {
                                None
                            } else {
                                selected_category.get().map(|cat| vec![cat])
                            }
                        })
                        .group_labels(group_labels())
                        .auto_focus(true)
                        .placeholder(Some(SharedString::from("Search Emoji & Symbols...")))
                        .search_bar_class(
                            "h-14 px-4 mb-2 flex-row items-center gap-3 border-b border-border",
                        )
                        .search_class("flex-1 text-lg text-foreground")
                        .list_class("flex-1")
                        .row_class("px-4 gap-2 py-1")
                        .item_class(
                            "flex-1 h-[78px] rounded-[10px] items-center justify-center text-[32px] \
                             bg-muted/45 border border-transparent \
                             hover:bg-accent/70 focus:bg-accent focus:border-ring active:scale-95",
                        )
                        .group_class(
                            "px-4 pt-3 pb-1.5 text-xs font-semibold text-muted-foreground",
                        )
                        .search_prefix(search_icon())
                        .search_suffix(category_trigger)
                        .footer(footer)
                        .empty(empty)
                        .on_query_change(move |q: &SharedString| {
                            query.set(q.clone());
                        })
                        .on_highlight_change(move |entry: &Option<EmojiEntry>| {
                            highlighted.set(entry.clone());
                        })
                        .on_select(move |event: &EmojiPickerEvent| {
                            if let EmojiPickerEvent::Select(emoji, base, _, _) = event {
                                on_select(emoji.clone(), base.clone());
                            }
                        })
                        .on_cancel(move || {
                            if filter_open.get_untracked() {
                                filter_open.set(false);
                            } else {
                                on_close_cancel();
                            }
                        }),
                )
                .child(category_menu)
        })
}
