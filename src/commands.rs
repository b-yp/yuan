//! 通用指令注册表（CommandRegistry）与内置扩展入口定义。
//!
//! - `Extension` 作为独立启动项（`EntryKind::Extension`），执行即启动该扩展主能力；
//! - `Command` 作为通用可注册动作（`EntryKind::Command`），核心、扩展或未来插件都可以通过
//!   `CommandRegistry::register` 注册可执行指令，并统一参与搜索、别名和快捷键绑定。

use std::collections::HashMap;
use std::rc::Rc;

use nsh_core::element::ImageSrc;
use nsh_core::prelude::*;

use crate::apps::{self, AppEntry, EntryKind};
use crate::bindings::{command_entry_id, extension_entry_id, quick_entry_id};
use crate::extensions::ExtensionHost;
use crate::quick_entries::{self, QuickEntry};

/// 通用指令或扩展入口的描述符。
#[derive(Clone)]
pub struct CommandDescriptor {
    pub id: String,
    pub name: String,
    pub subtitle: String,
    pub keywords: Vec<String>,
    pub prefixes: Vec<String>,
    pub action_hint: String,
    pub kind: EntryKind,
    pub icon: Option<ImageSrc>,
    handler: Rc<dyn Fn(Option<String>)>,
    toggle_handler: Option<Rc<dyn Fn()>>,
}

/// 统一管理所有扩展与可注册指令的注册表。
#[derive(Clone, Default)]
pub struct CommandRegistry {
    order: Vec<String>,
    items: HashMap<String, CommandDescriptor>,
}

impl PartialEq for CommandRegistry {
    fn eq(&self, other: &Self) -> bool {
        self.order == other.order
    }
}

impl CommandRegistry {
    /// 创建一个空的指令注册表。
    pub fn new() -> Self {
        Self::default()
    }

    /// 注册一个独立扩展启动项（`EntryKind::Extension`）。
    pub fn register_extension<F>(
        &mut self,
        raw_id: &str,
        name: impl Into<String>,
        subtitle: impl Into<String>,
        keywords: Vec<String>,
        handler: F,
    ) where
        F: Fn(Option<String>) + 'static,
    {
        self.register_extension_with_options(
            raw_id,
            name,
            subtitle,
            keywords,
            Vec::new(),
            "执行",
            None,
            handler,
            None,
        );
    }

    /// 注册一个带命令前缀、状态栏提示与切换回调的扩展启动项（`EntryKind::Extension`）。
    #[allow(clippy::too_many_arguments)]
    pub fn register_extension_with_options<F>(
        &mut self,
        raw_id: &str,
        name: impl Into<String>,
        subtitle: impl Into<String>,
        keywords: Vec<String>,
        prefixes: Vec<String>,
        action_hint: impl Into<String>,
        icon: Option<ImageSrc>,
        handler: F,
        toggle_handler: Option<Rc<dyn Fn()>>,
    ) where
        F: Fn(Option<String>) + 'static,
    {
        let id = extension_entry_id(raw_id);
        self.insert(CommandDescriptor {
            id,
            name: name.into(),
            subtitle: subtitle.into(),
            keywords,
            prefixes,
            action_hint: action_hint.into(),
            kind: EntryKind::Extension,
            icon,
            handler: Rc::new(handler),
            toggle_handler,
        });
    }

    /// 注册一条通用指令（`EntryKind::Command`）。核心模块、扩展或插件均可调用。
    pub fn register_command<F>(
        &mut self,
        raw_id: &str,
        name: impl Into<String>,
        subtitle: impl Into<String>,
        keywords: Vec<String>,
        handler: F,
    ) where
        F: Fn(Option<String>) + 'static,
    {
        let id = command_entry_id(raw_id);
        self.insert(CommandDescriptor {
            id,
            name: name.into(),
            subtitle: subtitle.into(),
            keywords,
            prefixes: Vec::new(),
            action_hint: "执行".to_owned(),
            kind: EntryKind::Command,
            icon: None,
            handler: Rc::new(handler),
            toggle_handler: None,
        });
    }

    fn insert(&mut self, descriptor: CommandDescriptor) {
        if !self.items.contains_key(&descriptor.id) {
            self.order.push(descriptor.id.clone());
        }
        self.items.insert(descriptor.id.clone(), descriptor);
    }

    /// 按注册顺序遍历所有已注册的扩展与指令。
    pub fn iter(&self) -> impl Iterator<Item = &CommandDescriptor> {
        self.order.iter().filter_map(|id| self.items.get(id))
    }

    /// 根据 `EntryId` 查找对应的扩展或指令。
    pub fn get(&self, id: &str) -> Option<&CommandDescriptor> {
        self.items.get(id)
    }

    /// 执行指定 `EntryId` 对应的扩展或指令。成功命中返回 `true`。
    pub fn execute(&self, id: &str, arg: Option<String>) -> bool {
        let Some(descriptor) = self.items.get(id) else {
            return false;
        };
        (descriptor.handler)(arg);
        true
    }

    /// 切换指定 `EntryId` 对应的扩展或指令（用于全局快捷键直达）。若无专属切换回调则回退为 `execute(id, None)`。
    pub fn toggle(&self, id: &str) -> bool {
        let Some(descriptor) = self.items.get(id) else {
            return false;
        };
        if let Some(toggle) = &descriptor.toggle_handler {
            toggle();
        } else {
            (descriptor.handler)(None);
        }
        true
    }

    /// 按搜索框输入匹配命令前缀（`<prefix>` 或 `<prefix> <arg>`），返回命中的描述符与可选参数。
    pub fn match_command_prefix<'a>(
        &'a self,
        input: &str,
    ) -> Option<(&'a CommandDescriptor, Option<String>)> {
        let trimmed = input.trim();
        if trimmed.is_empty() {
            return None;
        }
        let (cmd, arg) = trimmed
            .split_once(char::is_whitespace)
            .map_or((trimmed, None), |(c, a)| (c, Some(a.to_owned())));
        self.iter()
            .find(|desc| {
                desc.prefixes
                    .iter()
                    .any(|prefix| prefix.eq_ignore_ascii_case(cmd))
            })
            .map(|desc| (desc, arg))
    }

    /// 将所有已注册的扩展与指令投影为启动器统一条目列表。
    pub fn to_root_entries(&self) -> Vec<AppEntry> {
        self.iter()
            .map(|item| AppEntry {
                id: SharedString::from(item.id.clone()),
                name: SharedString::from(item.name.clone()),
                subtitle: SharedString::from(item.subtitle.clone()),
                launch_target: item.id.clone(),
                keywords: item.keywords.clone(),
                icon: item.icon.clone(),
                kind: item.kind,
            })
            .collect()
    }
}

/// 注册内置扩展与核心指令，返回构建好的 `CommandRegistry`。
pub fn build_builtin_registry<F1, F2>(
    extensions: &ExtensionHost,
    on_open_settings: F1,
    on_rescan_apps: F2,
) -> CommandRegistry
where
    F1: Fn() + 'static,
    F2: Fn() + 'static,
{
    let mut registry = CommandRegistry::new();
    extensions.register_into(&mut registry);
    registry.register_command(
        "open_settings",
        "打开设置",
        "指令 · Yuan 设置",
        vec![
            "settings".to_owned(),
            "preferences".to_owned(),
            "shezhi".to_owned(),
        ],
        move |_| on_open_settings(),
    );
    registry.register_command(
        "rescan_apps",
        "重新扫描应用",
        "指令 · 刷新本地应用列表",
        vec!["rescan".to_owned(), "refresh".to_owned(), "shuaxin".to_owned()],
        move |_| on_rescan_apps(),
    );
    registry
}

/// 按启动器选中项执行对应目标（应用、快捷入口、扩展或指令）。
pub fn launch_entry(app: &AppEntry, command_registry: Signal<CommandRegistry>) {
    match app.kind {
        EntryKind::App => {
            if let Err(err) = apps::launch_app(&app.launch_target) {
                eprintln!("Failed to launch {}: {}", app.name, err);
            }
        }
        EntryKind::Folder | EntryKind::File | EntryKind::Link => {
            quick_entries::open_quick_entry(app.kind, &app.launch_target);
        }
        EntryKind::Extension | EntryKind::Command => {
            let _ = command_registry.with_untracked(|reg| reg.execute(&app.id, None));
        }
    }
}

/// 按 `EntryId` 路由并执行对应条目（用于全局快捷键直达）。成功命中返回 `true`。
pub fn trigger_entry_by_id(
    entry_id: &str,
    command_registry: Signal<CommandRegistry>,
    quick_entries: Signal<Vec<QuickEntry>>,
    all_apps: Signal<Vec<AppEntry>>,
) -> bool {
    if command_registry.with_untracked(|reg| reg.toggle(entry_id)) {
        return true;
    }
    if let Some(entry) = quick_entries.with_untracked(|list| {
        list.iter()
            .find(|item| quick_entry_id(&item.id) == entry_id)
            .cloned()
    }) {
        quick_entries::open_quick_entry(entry.kind.into_entry_kind(), &entry.target);
        return true;
    }
    if let Some(app) = all_apps.with_untracked(|list| {
        list.iter()
            .find(|item| item.id.as_ref() == entry_id)
            .cloned()
    }) {
        let _ = apps::launch_app(&app.launch_target);
        return true;
    }
    false
}

/// 根据 `EntryId` 解析可读名称（用于快捷键冲突提示等场景）。
pub fn resolve_entry_name(
    entry_id: &str,
    command_registry: Signal<CommandRegistry>,
    quick_entries: Signal<Vec<QuickEntry>>,
    all_apps: Signal<Vec<AppEntry>>,
) -> String {
    if let Some(name) =
        command_registry.with_untracked(|reg| reg.get(entry_id).map(|item| item.name.clone()))
    {
        return name;
    }
    if let Some(name) = quick_entries.with_untracked(|list| {
        list.iter()
            .find(|item| quick_entry_id(&item.id) == entry_id)
            .map(|item| item.name.clone())
    }) {
        return name;
    }
    if let Some(name) = all_apps.with_untracked(|list| {
        list.iter()
            .find(|item| item.id.as_ref() == entry_id)
            .map(|item| item.name.to_string())
    }) {
        return name;
    }
    entry_id.to_owned()
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    #[test]
    fn registry_registers_and_executes_extensions_and_commands() {
        let mut registry = CommandRegistry::new();
        let called = Rc::new(Cell::new(0usize));
        let last_arg = Rc::new(std::cell::RefCell::new(None::<String>));

        let called_ext = Rc::clone(&called);
        let arg_ext = Rc::clone(&last_arg);
        registry.register_extension(
            "translate",
            "Translate",
            "扩展 · 搜狗翻译",
            vec!["fanyi".to_owned(), "翻译".to_owned()],
            move |arg| {
                called_ext.set(called_ext.get() + 1);
                *arg_ext.borrow_mut() = arg;
            },
        );

        let called_cmd = Rc::clone(&called);
        registry.register_command(
            "open_settings",
            "打开设置",
            "指令 · Yuan 设置",
            vec!["settings".to_owned(), "shezhi".to_owned()],
            move |_| {
                called_cmd.set(called_cmd.get() + 10);
            },
        );

        assert!(registry.execute("ext:translate", Some("hello".to_owned())));
        assert_eq!(called.get(), 1);
        assert_eq!(last_arg.borrow().as_deref(), Some("hello"));

        assert!(registry.execute("cmd:open_settings", None));
        assert_eq!(called.get(), 11);

        assert!(!registry.execute("cmd:missing", None));
        assert_eq!(registry.to_root_entries().len(), 2);
    }
}
