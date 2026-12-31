//! Calculator 内置扩展：在 Launcher 搜索框内提供免前缀实时算术与单位换算。

mod currency;
mod eval;
mod format;
mod settings;

use nsh_core::element::ImageSrc;
use nsh_core::prelude::*;

use crate::clipboard::platform;
use crate::extensions::Extension;
use crate::ui::{calculator_ext_icon, calculator_ext_icon_src};

pub use currency::track_rates_version;
pub use eval::{CalcResult, evaluate};
use settings::CalculatorSettings;

/// 将计算结果同步写入系统剪贴板，避免弹窗关闭取消异步任务。
pub fn copy_result(text: &str) {
    if let Err(err) = platform::write_clipboard_text(text) {
        eprintln!("calculator copy failed: {err}");
    }
}

/// 内置计算器扩展。
#[derive(Clone)]
pub struct CalculatorExtension {
    settings: CalculatorSettings,
}

impl Default for CalculatorExtension {
    fn default() -> Self {
        Self::new()
    }
}

impl CalculatorExtension {
    pub fn new() -> Self {
        currency::init_rates_signal();
        // 启动时从本地加载汇率缓存，过期则在后台线程异步刷新（零阻塞）
        currency::warmup_in_background();
        Self {
            settings: CalculatorSettings::load(),
        }
    }
}

impl Extension for CalculatorExtension {
    fn id(&self) -> &'static str {
        "calculator"
    }

    fn name(&self) -> &'static str {
        "Calculator"
    }

    fn subtitle(&self) -> &'static str {
        "扩展"
    }

    fn description(&self) -> &'static str {
        "在搜索框直接输入算术表达式或单位换算（如 5km to mi），回车复制结果。"
    }

    fn keywords(&self) -> Vec<String> {
        vec![
            "calc".to_owned(),
            "calculator".to_owned(),
            "math".to_owned(),
            "jisuanqi".to_owned(),
            "计算".to_owned(),
            "计算器".to_owned(),
            "换算".to_owned(),
        ]
    }

    fn command_prefixes(&self) -> &'static [&'static str] {
        &["calc", "="]
    }

    fn action_hint(&self) -> &'static str {
        "复制结果"
    }

    fn execute(&self, arg: Option<String>) {
        if let Some(expr) = arg {
            if let Some(res) = evaluate(&expr) {
                copy_result(&res.copy_text());
            }
        }
    }

    fn has_settings(&self) -> bool {
        true
    }

    fn launcher_icon(&self) -> Option<ImageSrc> {
        Some(calculator_ext_icon_src())
    }

    fn settings_icon(&self) -> AnyElement {
        calculator_ext_icon(18.0).into_element()
    }

    fn settings_header_icon(&self) -> AnyElement {
        calculator_ext_icon(64.0).into_element()
    }

    fn render_settings(&self) -> Option<AnyElement> {
        Some(settings::render_calculator_settings(self.settings))
    }
}
