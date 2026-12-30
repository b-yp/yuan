//! 设置窗口右下角的应用内更新胶囊提示条（参考 Nex 的 `UpdateNotice` 设计）。

use nsh_base::{button, theme};
use nsh_core::prelude::*;

use crate::updater::{self, UpdatePhase, UpdateState};

use super::icons::{arrow_down_icon, check_icon_on_primary, x_icon};

/// 渲染右下角悬浮胶囊更新提示条；无更新或当前会话已被用户关闭时不占位。
pub fn update_notice(
    update: UpdateState,
    on_open_about: impl Fn() + Copy + 'static,
) -> impl IntoElement {
    let visible = move || {
        if update.notice_dismissed.get() {
            return false;
        }
        matches!(
            update.phase.get(),
            UpdatePhase::Available { .. }
                | UpdatePhase::Downloading { .. }
                | UpdatePhase::Ready { .. }
        )
    };

    when(visible, move || {
        let icon_badge = move || {
            let phase = update.phase.get();
            match phase {
                UpdatePhase::Ready { .. } => view()
                    .size(px(20.0))
                    .rounded_full()
                    .bg(move || theme().primary)
                    .items_center()
                    .justify_center()
                    .child(check_icon_on_primary(12.0))
                    .into_element(),
                UpdatePhase::Downloading { .. } => view()
                    .size(px(20.0))
                    .rounded_full()
                    .bg(move || theme().muted)
                    .items_center()
                    .justify_center()
                    .child(
                        view()
                            .size(px(8.0))
                            .rounded_full()
                            .bg(move || theme().primary),
                    )
                    .into_element(),
                _ => view()
                    .size(px(20.0))
                    .rounded_full()
                    .bg(move || theme().primary)
                    .items_center()
                    .justify_center()
                    .child(arrow_down_icon(11.0))
                    .into_element(),
            }
        };

        let message_text = move || match update.phase.get() {
            UpdatePhase::Available { version, .. } => {
                SharedString::from(format!("发现新版本 v{version}"))
            }
            UpdatePhase::Downloading { version, progress } => {
                SharedString::from(format!("正在下载 v{version}（{progress}%）"))
            }
            UpdatePhase::Ready { version, .. } => {
                SharedString::from(format!("v{version} 已就绪，可重启更新"))
            }
            _ => SharedString::from(""),
        };

        let action_label = move || match update.phase.get() {
            UpdatePhase::Available { .. } => Some(SharedString::from("下载更新")),
            UpdatePhase::Ready { .. } => Some(SharedString::from("立即重启")),
            _ => None,
        };

        view()
            .absolute()
            .right_5()
            .bottom_5()
            .child(
                view()
                    .h(px(40.0))
                    .pl_2p5()
                    .pr_2()
                    .rounded_full()
                    .bg(move || theme().popover)
                    .border_1()
                    .border_color(move || theme().border)
                    .shadow_lg()
                    .flex_row()
                    .items_center()
                    .gap_2p5()
                    .child(
                        button()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .on_press(move || on_open_about())
                            .child(when(|| true, icon_badge))
                            .child(
                                text(message_text)
                                    .text_sm()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(move || theme().foreground),
                            ),
                    )
                    .child(when(
                        move || action_label().is_some(),
                        move || {
                            button()
                                .h(px(26.0))
                                .px_3()
                                .rounded_full()
                                .bg(move || theme().primary)
                                .hover(|s| s.bg(move || theme().primary.opacity(0.9)))
                                .active(|s| s.bg(move || theme().primary.opacity(0.8)))
                                .items_center()
                                .justify_center()
                                .on_press(move || match update.phase.get_untracked() {
                                    UpdatePhase::Available { .. } => updater::start_download(update),
                                    UpdatePhase::Ready { .. } => {
                                        updater::install_and_restart(update)
                                    }
                                    _ => {}
                                })
                                .child(
                                    text(move || {
                                        action_label().unwrap_or_else(|| SharedString::from(""))
                                    })
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(move || theme().primary_foreground),
                                )
                        },
                    ))
                    .child(
                        button()
                            .size(px(24.0))
                            .rounded_full()
                            .items_center()
                            .justify_center()
                            .hover(|s| s.bg(move || theme().muted))
                            .active(|s| s.bg(move || theme().muted.opacity(0.8)))
                            .on_press(move || updater::dismiss_notice(update))
                            .accessibility_label("关闭更新提示")
                            .child(x_icon(14.0)),
                    ),
            )
    })
}
