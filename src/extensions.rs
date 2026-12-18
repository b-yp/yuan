//! 标准内置扩展接口（`Extension`）与扩展宿主（`ExtensionHost`）。
//!
//! 所有内置扩展通过实现 [`Extension`] trait 接入统一生命周期：
//! - 向 [`CommandRegistry`] 注册搜索条目、命令前缀、提示文案与执行回调；
//! - 声明可选的默认全局快捷键与系统托盘菜单动作；
//! - 自行持有响应式状态并在需要时挂载独立窗口。

use std::rc::Rc;

use nsh_core::prelude::*;

use crate::bindings::extension_entry_id;
use crate::commands::CommandRegistry;
use crate::translate::TranslateExtension;

/// 标准内置扩展抽象。
pub trait Extension {
    /// 扩展唯一短 ID（如 `"translate"`），对应 `ext:<id>`。
    fn id(&self) -> &'static str;

    /// 展示名称。
    fn name(&self) -> &'static str;

    /// 副标题 / 描述。
    fn subtitle(&self) -> &'static str;

    /// 搜索关键词。
    fn keywords(&self) -> Vec<String> {
        Vec::new()
    }

    /// 可选默认全局快捷键（首次运行初始化时自动绑定）。
    fn default_hotkey(&self) -> Option<&'static str> {
        None
    }

    /// 可选命令前缀（支持在搜索框直接输入 `<prefix> <arg>` 触发）。
    fn command_prefixes(&self) -> &'static [&'static str] {
        &[]
    }

    /// 当输入匹配命令前缀时，状态栏右侧显示的 Enter 提示文案。
    fn action_hint(&self) -> &'static str {
        "执行"
    }

    /// 执行扩展主能力（可携带可选文本参数）。
    fn execute(&self, arg: Option<String>);

    /// 通过全局快捷键触发时的切换行为；默认直接执行 `execute(None)`。
    fn toggle(&self) {
        self.execute(None);
    }

    /// 可选的独立窗口或全局 UI 挂载点。
    fn render_window(&self) -> Option<AnyElement> {
        None
    }
}

/// 统一管理所有已装配内置扩展的宿主。
#[derive(Clone, Default)]
pub struct ExtensionHost {
    items: Vec<Rc<dyn Extension>>,
}

impl ExtensionHost {
    /// 使用指定扩展列表构造宿主。
    pub fn new(items: Vec<Rc<dyn Extension>>) -> Self {
        Self { items }
    }

    /// 构建包含全部内置扩展的默认宿主。
    pub fn builtin() -> Self {
        Self::new(vec![Rc::new(TranslateExtension::new())])
    }

    /// 将所有扩展注册到 [`CommandRegistry`]。
    pub fn register_into(&self, registry: &mut CommandRegistry) {
        for ext in &self.items {
            let ext_for_exec = Rc::clone(ext);
            let ext_for_toggle = Rc::clone(ext);
            let prefixes = ext
                .command_prefixes()
                .iter()
                .map(|p| (*p).to_owned())
                .collect();
            registry.register_extension_with_options(
                ext.id(),
                ext.name(),
                ext.subtitle(),
                ext.keywords(),
                prefixes,
                ext.action_hint(),
                move |arg| ext_for_exec.execute(arg),
                Some(Rc::new(move || ext_for_toggle.toggle())),
            );
        }
    }

    /// 收集所有扩展声明的默认全局快捷键：`(EntryId, shortcut)`。
    pub fn default_hotkeys(&self) -> Vec<(String, &'static str)> {
        self.items
            .iter()
            .filter_map(|ext| {
                ext.default_hotkey()
                    .map(|hotkey| (extension_entry_id(ext.id()), hotkey))
            })
            .collect()
    }

    /// 收集所有扩展提供的独立窗口元素。
    pub fn render_windows(&self) -> Vec<AnyElement> {
        self.items
            .iter()
            .filter_map(|ext| ext.render_window())
            .collect()
    }
}
