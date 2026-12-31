use nsh_app_yuan::apps::{AppEntry, EntryKind};
use nsh_app_yuan::commands::CommandRegistry;
use nsh_app_yuan::extensions::ExtensionHost;
use nsh_app_yuan::quick_entries::QuickEntry;
use nsh_app_yuan::settings::GeneralSettingsState;
use nsh_app_yuan::{launcher_panel, settings_panel};
use nsh_core::platform::Appearance;
use nsh_core::prelude::*;
use nsh_engine::{EngineConfig, Points, Root, Size};
use nsh_testing::Headless;

#[component]
fn TestLauncher() -> impl IntoElement {
    let apps = signal(vec![
        AppEntry {
            id: SharedString::from("vscode"),
            name: SharedString::from("Visual Studio Code"),
            subtitle: SharedString::from("应用"),
            launch_target: "shell:AppsFolder\\Code".to_owned(),
            keywords: vec!["visual studio code".to_owned(), "editor".to_owned()],
            icon: None,
            kind: EntryKind::App,
        },
        AppEntry {
            id: SharedString::from("notepad"),
            name: SharedString::from("Notepad"),
            subtitle: SharedString::from("应用"),
            launch_target: "shell:AppsFolder\\Notepad".to_owned(),
            keywords: vec!["notepad".to_owned()],
            icon: None,
            kind: EntryKind::App,
        },
        AppEntry {
            id: SharedString::from("edge"),
            name: SharedString::from("Microsoft Edge"),
            subtitle: SharedString::from("应用"),
            launch_target: "shell:AppsFolder\\Edge".to_owned(),
            keywords: vec!["microsoft edge".to_owned(), "browser".to_owned()],
            icon: None,
            kind: EntryKind::App,
        },
    ]);
    let quick_entries = signal(Vec::<QuickEntry>::new());
    let command_entries = signal(Vec::<AppEntry>::new());
    let mut registry = CommandRegistry::new();
    registry.register_extension_with_options(
        "translate",
        "Translate",
        "扩展 · 搜狗翻译",
        vec!["fanyi".to_owned(), "翻译".to_owned()],
        vec!["translate".to_owned()],
        "翻译",
        None,
        |_| {},
        None,
    );
    let command_registry = signal(registry);
    let entry_bindings = signal(nsh_app_yuan::bindings::EntryBindings::default());
    let loading = signal(false);
    let query = signal(String::new());
    let launched = signal(SharedString::from("none"));
    let settings_opened = signal(false);

    let launcher_panel_opacity = signal(0.85f32);
    let update = nsh_app_yuan::updater::UpdateState::new();

    view().flex_1().child(
        view().flex_1().child(launcher_panel(
            apps,
            quick_entries,
            command_entries,
            command_registry,
            entry_bindings,
            loading,
            query,
            launcher_panel_opacity,
            update,
            || {},
            move |app| launched.set(app.name.clone()),
            move || settings_opened.set(true),
            move || settings_opened.set(true),
        )),
    )
    .child(text(move || format!("launched:{}", launched.get())))
    .child(text(move || format!("settings:{}", settings_opened.get())))
}

#[test]
fn filters_and_launches_apps_with_keyboard_and_press() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(720.0), Points(480.0)),
        ..EngineConfig::new(Root::of::<TestLauncher>())
    })
    .unwrap();

    // All sample apps are initially visible and status bar shows total count.
    app.wait_for("Visual Studio Code")?;
    app.wait_for("Notepad")?;
    app.wait_for("Microsoft Edge")?;
    app.wait_for("共 3 个项目")?;

    // Type initials "vsc" -> filters down to Visual Studio Code and updates status bar.
    app.type_text("text:输入应用、文件夹、文件或链接筛选...", "vsc")?;
    app.wait_for_gone("Notepad", std::time::Duration::from_secs(1))?;
    assert!(app.screen().shows("Visual Studio Code"));
    app.wait_for("匹配 1 个结果")?;

    // Submit launches the top match.
    app.submit("text:vsc")?;
    app.wait_for("text:launched:Visual Studio Code")?;

    // Clear and test keyboard ArrowDown / ArrowUp selection.
    app.clear("text:vsc")?;
    app.wait_for("Notepad")?;
    app.press_key("down")?;
    app.submit("text:输入应用、文件夹、文件或链接筛选...")?;
    app.wait_for("text:launched:Notepad")?;

    // Empty match shows empty state and status bar reflects zero matches.
    app.type_text("text:输入应用、文件夹、文件或链接筛选...", "nonexistent_app_xyz")?;
    app.wait_for("未找到匹配的应用")?;
    app.wait_for("无匹配结果")?;

    // Typing `translate` switches the enter hint to "翻译".
    app.clear("text:nonexistent_app_xyz")?;
    app.type_text("text:输入应用、文件夹、文件或链接筛选...", "translate hello")?;
    app.wait_for("翻译")?;

    // Clear and filter "edge" -> press row directly.
    app.clear("text:translate hello")?;
    app.type_text("text:输入应用、文件夹、文件或链接筛选...", "edge")?;
    app.wait_for("Microsoft Edge")?;
    app.press("Microsoft Edge")?;
    app.wait_for("text:launched:Microsoft Edge")?;

    // Pressing the logo button triggers opening settings.
    app.press("label:打开设置")?;
    app.wait_for("text:settings:true")?;

    Ok(())
}

#[component]
fn TestSettings() -> impl IntoElement {
    let closed = signal(false);
    let appearance = signal(Appearance::System);
    let window_opacity = signal(0.85f32);
    let launcher_shortcut = signal("alt+space".to_owned());
    let shortcut_error = signal(None::<String>);
    let autostart_enabled = signal(false);
    let autostart_busy = signal(false);
    let autostart_error = signal(None::<String>);
    let state = GeneralSettingsState {
        appearance,
        window_opacity,
        launcher_shortcut,
        shortcut_error,
        autostart_enabled,
        autostart_busy,
        autostart_error,
        quick_entries: signal(Vec::new()),
        all_apps: signal(Vec::new()),
        command_entries: signal(Vec::new()),
        entry_bindings: signal(nsh_app_yuan::bindings::EntryBindings::default()),
        entry_hotkey_error: signal(None),
        active_tab: signal(nsh_app_yuan::settings::SettingsTab::General),
        update: nsh_app_yuan::updater::UpdateState::new(),
    };
    view()
        .flex_1()
        .child(settings_panel(
            state,
            ExtensionHost::builtin(),
            move |next| appearance.set(next),
            move |next| window_opacity.set(next),
            move |next| window_opacity.set(next),
            move |next| launcher_shortcut.set(next),
            move |next| autostart_enabled.set(next),
            |_, _| {},
            |_| {},
            move || closed.set(true),
        ))
        .child(text(move || format!("appearance:{:?}", appearance.get())))
        .child(text(move || format!("autostart:{}", autostart_enabled.get())))
        .child(text(move || format!("shortcut:{}", launcher_shortcut.get())))
        .child(text(move || format!("closed:{}", closed.get())))
}

#[test]
fn renders_settings_panel_general_and_about_pages() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(720.0), Points(500.0)),
        ..EngineConfig::new(Root::of::<TestSettings>())
    })
    .unwrap();

    // 默认进入「通用」页面，展示外观主题、窗口透明度、开机自启与窗口快捷键设置
    app.wait_for("设置")?;
    app.wait_for("通用")?;
    app.wait_for("常规")?;
    app.wait_for("外观主题")?;
    app.wait_for("跟随系统")?;
    app.wait_for("浅色")?;
    app.wait_for("深色")?;
    app.wait_for("text:appearance:System")?;
    app.wait_for("窗口透明度")?;
    app.wait_for("85%")?;
    app.wait_for("开机自启")?;
    app.wait_for("text:autostart:false")?;
    app.wait_for("窗口与快捷键")?;
    app.wait_for("显示主窗口")?;
    app.wait_for("text:shortcut:alt+space")?;

    // 切换外观主题
    app.press("深色")?;
    app.wait_for("text:appearance:Dark")?;
    app.press("浅色")?;
    app.wait_for("text:appearance:Light")?;

    // 切换开机自启开关
    app.press("label:开机自启")?;
    app.wait_for("text:autostart:true")?;

    // 点击快捷键按钮进入录制态
    app.press("Alt+Space")?;
    app.wait_for("按下快捷键...")?;
    app.wait_for("text:closed:false")?;

    // 切换到「关于」页面（同时退出录制态）
    app.press("label:关于")?;
    app.wait_for("Yuan")?;
    app.wait_for("轻量、高效的桌面应用启动器与效率工具")?;
    app.wait_for("Rust · Native Shell")?;
    app.wait_for("GitHub 仓库")?;
    app.wait_for("github.com/b-yp/yuan")?;

    // 切换到侧边栏扩展分区中的「Translate」独立设置页
    app.press("label:Translate")?;
    app.wait_for("翻译偏好")?;
    app.wait_for("翻译引擎")?;
    app.wait_for("自动读取剪贴板")?;
    app.wait_for("扩展信息")?;
    app.wait_for("text:ext:translate")?;

    Ok(())
}

#[component]
fn TestCustomShortcutSettings() -> impl IntoElement {
    let launcher_shortcut = signal("ctrl+shift+k".to_owned());
    let shortcut_error = signal(None::<String>);
    let state = GeneralSettingsState {
        appearance: signal(Appearance::System),
        window_opacity: signal(0.85f32),
        launcher_shortcut,
        shortcut_error,
        autostart_enabled: signal(false),
        autostart_busy: signal(false),
        autostart_error: signal(None::<String>),
        quick_entries: signal(Vec::new()),
        all_apps: signal(Vec::new()),
        command_entries: signal(Vec::new()),
        entry_bindings: signal(nsh_app_yuan::bindings::EntryBindings::default()),
        entry_hotkey_error: signal(None),
        active_tab: signal(nsh_app_yuan::settings::SettingsTab::General),
        update: nsh_app_yuan::updater::UpdateState::new(),
    };
    view()
        .flex_1()
        .child(settings_panel(
            state,
            ExtensionHost::default(),
            |_| {},
            |_| {},
            |_| {},
            move |next| launcher_shortcut.set(next),
            |_| {},
            |_, _| {},
            |_| {},
            || {},
        ))
        .child(text(move || format!("shortcut:{}", launcher_shortcut.get())))
}

#[test]
fn resets_custom_launcher_shortcut_to_default() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig {
        viewport: Size::new(Points(720.0), Points(500.0)),
        ..EngineConfig::new(Root::of::<TestCustomShortcutSettings>())
    })
    .unwrap();

    app.wait_for("text:shortcut:ctrl+shift+k")?;
    app.press("label:恢复默认快捷键")?;
    app.wait_for("text:shortcut:alt+space")?;

    Ok(())
}
