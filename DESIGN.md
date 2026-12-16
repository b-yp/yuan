# Yuan Design Standards & Motion Inventory

## Design Standards (Desktop Launcher)
- **Surface**: Translucent popover panel (`theme().popover`) with `WindowsBackdrop`, 1px `theme().border`, `12px` outer radius, `8px` row radius.
- **Typography**: `theme().foreground` for primary app name (`14px`, medium), `theme().muted_foreground` for subtitle/path (`12px`), `18px` search input.
- **Spacing & Density**: Desktop compact controls (`56px` search bar, `44px` result rows, `16px` horizontal padding, `4px` list gap).
- **Keyboard & Accessibility**:
  - `ArrowDown` / `ArrowUp` moves selection and scrolls row into view.
  - `Enter` launches the selected application (or executes `translate` command).
  - `Escape` dismisses the launcher popup.
  - Every result row uses `nsh_base::button()` with accessible label and visible selected/hover/pressed states.

## Motion Inventory
- **Result row hover wash**: Native `.hover(|s| s.bg(move || theme().accent.opacity(0.6)))` — instant pointer feedback without Rust re-renders.
- **Result row press**: Native `.active(|s| s.opacity(0.8))` — tactile press feedback.
- **Selection highlight**: Bound `.style_when(selected, |s| s.bg(move || theme().accent))` — tracks active keyboard/pointer selection.
- **Scroll reveal**: `list_ref.scroll_to_index(idx, percentage(0.5), px(0.0), true)` — smooth scroll when navigating with arrow keys (respects reduced motion natively).

## Design Standards (Settings Window)
- **Shell**: Sidebar workspace (`200px` persistent navigation sidebar + `flex-1` detail pane) in a `720×500` normal window, centered on open, using `TitleBarStyle::Hidden` (`40px` height) with `title_bar()` insets and `.window_drag(true)` header regions.
- **Surface**: `theme().background` for detail pane, `theme().muted.opacity(0.35)` for sidebar, `theme().card` with `1px` `theme().border` and `10px` radius for grouped info/setting cards.
- **Navigation**: `SettingsTab` enum (`General`, `QuickEntries`, `About`) drives sidebar items (`36px` height, `8px` radius, `16px` icon + `14px` label), defaulting to `General`.
- **General Settings (`SettingsTab::General`)**:
  - Grouped sections (`max_w(460px)`) with `12px` `theme().muted_foreground` section header above `settings_card`.
  - Setting rows (`min_h(56px)`) with `14px` primary label, `12px` `theme().muted_foreground` description, and right-aligned control.
  - **Setting Switch (`src/ui/switch.rs`)**: `nsh_base::switch()` (`38×22px` pill track, `2px` inset, `18×18px` thumb) using `theme().muted` + `theme().border` when off and `theme().primary` when on, thumb `theme().background` translating `16px` on check.
  - **Segmented Control (`src/ui/segmented.rs`)**: `nsh_base::toggle_group()` (`h(30px)`, `p(2px)`, `8px` radius, `theme().muted.opacity(0.7)` track) with `nsh_base::toggle()` items (`h(24px)`, `6px` radius, selected `theme().background` pill).
  - **Setting Slider (`src/ui/slider.rs`)**: `nsh_base::slider()` (`140px` track, `5px` `theme().muted` indicator rail, `theme().primary` active range, `14px` `theme().background` thumb with `2px` `theme().primary` border) paired with a right-aligned `36px` percentage readout (`30%–100%`).
  - **Shortcut Recorder (`src/ui/shortcut.rs`)**: `nsh_base::button()` (`h(28px)`, `px(10px)`, `6px` radius) displaying OS-formatted shortcut (`Alt+Space` / `⌥Space`), entering live capture mode on press (`theme().primary` border + `theme().primary.opacity(0.1)` fill, `"按下快捷键..."`), supporting `Escape` to cancel without closing settings, blur to cancel, modifier validation, and inline `theme().destructive` error feedback. Shows a `reset_shortcut_button` when customized.
- **Quick Entries (`SettingsTab::QuickEntries`)**:
  - Grouped sections (`max_w(460px)`) matching `General`: an **Add Entry** card combining a top drop-zone (`36×36px` icon badge, drag-over `theme().primary.opacity(0.08)` highlight) and a separated bottom toolbar (single-line URL/path input + primary add button + compact `文件夹`/`文件`/`剪贴板` pickers), followed by the **Added** list card with live item count.
  - Entry rows (`min_h(56px)`) display a `32×32px` type-tinted icon badge, name + `10px` kind pill badge, single-line path/URL subtitle, and subtle rename/delete icon buttons.
- **Entry**: Search bar brand logo wrapped in `logo_button` (`ui` layer) with hover wash, press scale, and `accessibility_label("打开设置")`.

## Motion Inventory (Settings Window)
- **Logo button hover & press**: `transition_colors` + `transition_transform` — hover wash `theme().accent.opacity(0.6)`, press `scale(0.95)` + `opacity(0.85)` (`fast`).
- **Sidebar nav item hover & press**: `transition_colors` — hover wash `theme().accent.opacity(0.6)`, active `opacity(0.8)`, selected `theme().accent` (`instant`).
- **Shortcut recorder hover, press & recording**: `transition_colors` + `transition_transform` — hover wash `theme().accent.opacity(0.6)`, press `scale(0.97)` + `opacity(0.85)`, recording state highlights border `theme().primary` and tint `theme().primary.opacity(0.1)`.
- **Setting switch toggle**: `transition_colors` on track (`theme().muted` ↔ `theme().primary`) + `transition_transform` on thumb (`translate_x(0)` ↔ `translate_x(16px)`).
- **Segmented control hover, press & sliding pill**: `transition_transform` on the active background pill (`translate_x(idx * 70px)` across equal-width `68px` segments), plus `transition_colors` on each `toggle` (`hover` wash `theme().accent.opacity(0.45)`, `active` `opacity(0.85)`).
- **Window opacity slider**: Real-time `window_opacity` signal updates launcher `theme().popover.opacity(...)` during drag; `on_change_end` persists on release.
- **Reset shortcut button hover & press**: `transition_colors` + `transition_transform` — hover wash `theme().accent.opacity(0.6)`, press `scale(0.95)` + `opacity(0.85)`.
- **Tab content switch**: Conditional render via `when` on `active_tab` — instant swap for crisp desktop preference switching.
- **Quick entry drop-zone & row hover**: `transition_colors` on drop-zone border/fill (`theme().primary` + `theme().primary.opacity(0.08)` on drag enter) and row hover wash (`theme().accent.opacity(0.25)`), plus `transition_transform` press feedback (`scale(0.97)`) on toolbar action buttons.
- **Reduced motion**: Native transitions respect system reduced-motion preferences automatically.
