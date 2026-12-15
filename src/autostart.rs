//! 开机自启（登录项）状态查询与切换逻辑。

use nsh_core::desktop::LaunchAtLoginError;
use nsh_core::element::desktop::{launch_at_login, set_launch_at_login};
use nsh_core::prelude::*;

/// 从系统同步当前的开机自启状态到 `enabled` 信号。
pub fn refresh_launch_at_login(owner: Owner, enabled: Signal<bool>) {
    owner.run(|| {
        spawn(async move {
            let current = launch_at_login().await;
            enabled.set(current);
        });
    });
}

/// 切换开机自启状态：先乐观更新 UI，若系统拒绝或不可用则自动回滚并写入错误提示。
pub fn update_launch_at_login(
    owner: Owner,
    enabled: Signal<bool>,
    busy: Signal<bool>,
    error_message: Signal<Option<String>>,
    next: bool,
) {
    if busy.get_untracked() {
        return;
    }

    let previous = enabled.get_untracked();
    enabled.set(next);
    busy.set(true);
    error_message.set(None);

    owner.run(|| {
        spawn(async move {
            match set_launch_at_login(next).await {
                Ok(()) => {
                    if cfg!(not(target_os = "macos")) {
                        let confirmed = launch_at_login().await;
                        enabled.set(confirmed);
                    }
                    error_message.set(None);
                }
                Err(err) => {
                    enabled.set(previous);
                    error_message.set(Some(format_launch_at_login_error(&err)));
                }
            }
            busy.set(false);
        });
    });
}

fn format_launch_at_login_error(err: &LaunchAtLoginError) -> String {
    match err {
        LaunchAtLoginError::Unavailable => {
            "仅打包后的独立桌面应用支持设置开机自启（开发预览模式不可用）".to_owned()
        }
        LaunchAtLoginError::Denied => "缺少开机自启应用权限配置".to_owned(),
        LaunchAtLoginError::System(io_err) => format!("设置开机自启失败：{io_err}"),
        _ => format!("设置开机自启失败：{err}"),
    }
}
