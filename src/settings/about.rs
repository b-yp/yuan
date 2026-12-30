//! 「关于」设置页面。

use nsh_base::{button, theme};
use nsh_core::prelude::*;

use crate::ui::{brand_logo, info_row, link_row, setting_row, setting_switch, settings_card};
use crate::updater::{self, UpdatePhase, UpdateState};

/// 「关于」页面内容。
pub(super) fn about_page(update: UpdateState) -> impl IntoElement {
    let version = concat!("v", env!("CARGO_PKG_VERSION"));

    let status_desc = move || match update.phase.get() {
        UpdatePhase::Idle => SharedString::from("后台自动检查来自 GitHub Releases 的新版本"),
        UpdatePhase::Checking => SharedString::from("正在检查更新…"),
        UpdatePhase::UpToDate => SharedString::from("当前已是最新版本"),
        UpdatePhase::Available { version, .. } => {
            SharedString::from(format!("发现新版本 v{version}，点击右侧按钮开始下载"))
        }
        UpdatePhase::Downloading { version, progress } => {
            SharedString::from(format!("正在下载 v{version}（{progress}%）…"))
        }
        UpdatePhase::Ready { version, .. } => {
            SharedString::from(format!("新版本 v{version} 已就绪，重启后完成更新"))
        }
        UpdatePhase::Failed { message } => SharedString::from(message),
    };

    let action_label = move || match update.phase.get() {
        UpdatePhase::Checking => SharedString::from("检查中…"),
        UpdatePhase::Available { .. } => SharedString::from("下载更新"),
        UpdatePhase::Downloading { progress, .. } => SharedString::from(format!("{progress}%")),
        UpdatePhase::Ready { .. } => SharedString::from("立即重启"),
        _ => SharedString::from("检查更新"),
    };

    let action_busy = move || {
        matches!(
            update.phase.get(),
            UpdatePhase::Checking | UpdatePhase::Downloading { .. }
        )
    };

    let update_action_btn = button()
        .h(px(30.0))
        .px_3p5()
        .rounded(px(7.0))
        .bg(move || match update.phase.get() {
            UpdatePhase::Ready { .. } | UpdatePhase::Available { .. } => theme().primary,
            _ => theme().muted,
        })
        .hover(|s| {
            s.bg(move || match update.phase.get() {
                UpdatePhase::Ready { .. } | UpdatePhase::Available { .. } => {
                    theme().primary.opacity(0.9)
                }
                _ => theme().muted.opacity(0.85),
            })
        })
        .active(|s| {
            s.bg(move || match update.phase.get() {
                UpdatePhase::Ready { .. } | UpdatePhase::Available { .. } => {
                    theme().primary.opacity(0.8)
                }
                _ => theme().muted.opacity(0.75),
            })
        })
        .disabled(action_busy)
        .items_center()
        .justify_center()
        .on_press(move || match update.phase.get_untracked() {
            UpdatePhase::Available { .. } => updater::start_download(update),
            UpdatePhase::Ready { .. } => updater::install_and_restart(update),
            UpdatePhase::Checking | UpdatePhase::Downloading { .. } => {}
            _ => updater::check_for_update(update, true),
        })
        .child(
            text(action_label)
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || match update.phase.get() {
                    UpdatePhase::Ready { .. } | UpdatePhase::Available { .. } => {
                        theme().primary_foreground
                    }
                    _ => theme().foreground,
                }),
        );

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
            setting_row(
                "自动更新",
                Some("开启后在后台自动下载新版本并提示重启；关闭后仅提示有更新"),
                setting_switch(
                    move || update.auto_update.get(),
                    || false,
                    "自动更新",
                    move |enabled| updater::set_auto_update(update, enabled),
                ),
                true,
            )
            .into_element(),
            view()
                .w_full()
                .px_4()
                .py_3p5()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_4()
                .child(
                    view()
                        .flex_1()
                        .min_w(px(0.0))
                        .flex_col()
                        .gap_1()
                        .child(
                            text("软件更新")
                                .text_sm()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(move || theme().foreground),
                        )
                        .child(text(status_desc).text_xs().text_color(move || {
                            match update.phase.get() {
                                UpdatePhase::Failed { .. } => theme().destructive,
                                UpdatePhase::Ready { .. } | UpdatePhase::Available { .. } => {
                                    theme().primary
                                }
                                _ => theme().muted_foreground,
                            }
                        })),
                )
                .child(update_action_btn)
                .into_element(),
        ]))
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
