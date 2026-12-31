//! Reusable UI layer for Yuan, wrapping `nsh_base` controls with theme tokens.

pub mod button;
pub mod card;
pub mod icons;
pub mod list_item;
pub mod segmented;
pub mod shortcut;
pub mod slider;
pub mod status_bar;
pub mod switch;
pub mod update_notice;

pub use button::{logo_button, sidebar_nav_item};
pub use card::{
    extension_info_section, extension_settings_header, info_row, link_row, section_title,
    setting_row, settings_card,
};
pub use icons::{
    about_icon, app_icon, arrow_down_icon, brand_logo, calculator_ext_icon,
    calculator_ext_icon_src, check_icon, check_icon_on_primary,
    chevron_down_icon, clipboard_ext_icon, clipboard_ext_icon_src, clipboard_icon,
    clipboard_icon_on_primary, command_icon, copy_icon, edit_icon, emoji_ext_icon,
    emoji_ext_icon_src, extension_icon, extension_icon_on_primary, file_icon, files_icon,
    folder_icon, general_icon, image_icon, keyboard_icon, link_icon, pin_icon, quick_entry_icon,
    rotate_ccw_icon, search_icon, smile_icon, smile_icon_on_primary, star_icon, text_icon,
    translate_ext_icon, translate_ext_icon_src, translate_icon, translate_icon_on_primary,
    trash_icon, upload_icon, x_icon,
};
pub use list_item::app_row;
pub use segmented::segmented_control;
pub use shortcut::{clearable_shortcut_recorder, reset_shortcut_button, shortcut_recorder};
pub use slider::setting_slider;
pub use status_bar::{keycap, status_bar, status_bar_with_update};
pub use switch::setting_switch;
pub use update_notice::update_notice;
