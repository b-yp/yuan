//! 应用模块声明与原生模块导出（仅保留入口导出，不承载业务逻辑）。

pub mod app;
pub mod apps;
pub mod autostart;
pub mod bindings;
pub mod calculator;
pub mod clipboard;
pub mod commands;
pub mod emoji;
pub mod extensions;
pub mod launcher;
pub mod quick_entries;
pub mod settings;
pub mod shortcut;
pub mod theme;
pub mod translate;
pub mod tray;
pub mod ui;
pub mod updater;

use nsh_core::prelude::*;

pub use app::App;
pub use launcher::launcher_panel;
pub use settings::settings_panel;

/// `yuan/native` 导出注册（供 TSX 入口引入）。
#[native_module("yuan/native")]
fn native(registry: &mut Registry) {
    registry.register::<App>();
}
