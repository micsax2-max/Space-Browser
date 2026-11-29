---
trigger: always_on
---

# SpaceBrowser & Space-SML.com Architectural Memory (`AGENTS.md`)

## 1. Zero Right-Edge Overflow in Multi-Column Grids (`home.space` & `space-sml.com`)
- **Rule**: No widget inside a 12-column grid cell (`span: 1..12`) may ever allocate a width larger than its allocated column inner width (`outer_w` / `panel_inner_w` / `inner_w`). If a left-hand column expands beyond its allocated `outer_w` inside `ui.horizontal_top`, it pushes the right-hand sibling column (such as the `sql_table` Telemetry section on `home.space`) off the right edge of the window.
- **Required Safeguards**:
  1. **Grid Columns (`render_span_aware_blocks` in `src/renderer.rs`)**: Every column UI in `ui.horizontal_top` must set `ui.set_width(outer_w); ui.set_max_width(outer_w); ui.style_mut().wrap_mode = Some(TextWrapMode::Wrap);`.
  2. **`details` / `accordion` (`src/renderer.rs`)**: `egui 0.29`'s `egui::CollapsingHeader` hardcodes `TextWrapMode::Extend` on its header galley and ignores `ui.style().wrap_mode` and `ui.set_max_width`. Never use `egui::CollapsingHeader` inside grid columns; always render `"details" | "accordion"` with a custom wrapped `egui::Label::new(...).wrap_mode(TextWrapMode::Wrap).sense(Sense::click())` inside `allocate_ui_with_layout(Vec2::new(det_w, 0.0), ...)` so long `<summary>` labels wrap cleanly inside narrow 6-column panels without expanding the column and pushing sibling panels (such as `sql_table`) off the right edge.
  3. **`sql_table` (`render_sql_result_grid` in `src/sql_db.rs`) & `table` (`render_table` in `src/renderer.rs`)**: Compute proportional column widths (`col_widths`) from damped character-length weights (`powf(0.68)` / `sqrt()`) and scale `col_widths` whenever `col_widths.iter().sum() > usable_cols_w` so every column (including the rightmost `price` column) wraps and fits 100% inside `inner_w` at every viewport width (`640px..1460px`).

## 2. Sub-Pixel Vertical Panel Snapping (`snap_vertical: true`) Between SpaceIDE and SpaceBrowser
- **Rule**: Side-by-side panels/cards in a multi-column row (`row.len() >= 2`) must align their bottom borders to within `<= 0.5px` in both SpaceIDE and SpaceBrowser.
- **Required Safeguards**:
  1. **`card` Header Parity**: Both SpaceBrowser (`src/renderer.rs`) and SpaceIDE (`src/ide.rs`) must render `badge`, `title`, `author`, `headline`, and `subtitle`/`status` on `"card"` as well as `"panel"`.
  2. **Natural Height Measurement + `ui.set_min_height(target_inner_h)`**:
     - Measure `let natural_inner_h = ui.min_rect().height();` **after** rendering all children inside the frame closure.
     - Never use `ui.add_space(filler)` after the last child widget to pad a card to `target_inner_h`, because `egui` places `add_space` at `ui.cursor().min.y = ui.min_rect().max.y + ui.spacing().item_spacing.y`, which adds an extra `+item_spacing.y` (`6px–8px`) to whichever card received filler.
     - Instead, call `ui.allocate_rect(Rect::from_min_size(ui.min_rect().min, Vec2::new(1.0, target_inner_h)), Sense::hover())` (where `target_inner_h = min_h - pad_val * 2.0`, matching `egui::Frame::total_margin()`) and record `self.current_col_snap_filler += target_inner_h - natural_inner_h`.
     - Subtract `self.current_col_snap_filler` from `col_resp.response.rect.height()` when recording `measured_natural_max_h` so row heights converge in a single pass with `0.0px` drift and zero feedback loop.
