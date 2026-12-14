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
- **Surface**: `theme().background` for detail pane, `theme().muted.opacity(0.35)` for sidebar, `theme().card` with `1px` `theme().border` and `10px` radius for grouped info cards.
- **Navigation**: `SettingsTab` enum drives sidebar items (`36px` height, `8px` radius, `16px` icon + `14px` label) so future categories (General, Shortcuts, Quick Access) plug in directly.
- **Entry**: Search bar brand logo wrapped in `logo_button` (`ui` layer) with hover wash, press scale, and `accessibility_label("打开设置")`.

## Motion Inventory (Settings Window)
- **Logo button hover & press**: `transition_colors` + `transition_transform` — hover wash `theme().accent.opacity(0.6)`, press `scale(0.95)` + `opacity(0.85)` (`fast`).
- **Sidebar nav item hover & press**: `transition_colors` — hover wash `theme().accent.opacity(0.6)`, active `opacity(0.8)`, selected `theme().accent` (`instant`).
- **Tab content switch**: Conditional render via `when` on `active_tab` — instant swap for crisp desktop preference switching.
- **Reduced motion**: Native transitions respect system reduced-motion preferences automatically.
