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
