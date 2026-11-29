use crate::i18n;
use crate::parser::SmlNode;
use eframe::egui::{self, Color32, Rect, RichText, Rounding, Stroke, Vec2};
use std::collections::HashSet;
use std::path::PathBuf;

/// Smoothly auto-scrolls an enclosing `egui::ScrollArea` when the user left-clicks and drags
/// selection inside a `TextEdit::multiline` near or past the top/bottom of `scroll_clip_rect`.
/// Pair this with `.drag_to_scroll(false)` on the `ScrollArea` so left-click text selection
/// never stops at the bottom of the visible viewport!
pub fn auto_scroll_multiline_on_drag(
    ctx: &egui::Context,
    ui: &mut egui::Ui,
    scroll_clip_rect: Rect,
    text_resp: &egui::Response,
) {
    let (primary_down, pointer_pos) =
        ctx.input(|i| (i.pointer.primary_down(), i.pointer.interact_pos()));
    if !primary_down {
        return;
    }
    let Some(pos) = pointer_pos else {
        return;
    };
    let active_in_editor = text_resp.has_focus()
        || text_resp.dragged()
        || ctx.is_being_dragged(text_resp.id)
        || (scroll_clip_rect.x_range().contains(pos.x) && text_resp.hovered());
    if !active_in_editor {
        return;
    }

    // Horizontal tolerance so dragging slightly outside the right/bottom edge still scrolls smoothly
    if pos.x < scroll_clip_rect.left() - 80.0 || pos.x > scroll_clip_rect.right() + 120.0 {
        return;
    }

    let edge_band = 32.0_f32;
    let bottom_trigger = scroll_clip_rect.bottom() - edge_band;
    let top_trigger = scroll_clip_rect.top() + edge_band;

    if pos.y > bottom_trigger {
        let dist = (pos.y - bottom_trigger).clamp(2.0, 180.0);
        let speed = (4.5 + dist * 0.28).clamp(5.0, 48.0);
        // Negative delta.y scrolls content UP (revealing more code further down!)
        ui.scroll_with_delta(Vec2::new(0.0, -speed));
        ctx.request_repaint();
    } else if pos.y < top_trigger {
        let dist = (top_trigger - pos.y).clamp(2.0, 180.0);
        let speed = (4.5 + dist * 0.28).clamp(5.0, 48.0);
        // Positive delta.y scrolls content DOWN (revealing code further up!)
        ui.scroll_with_delta(Vec2::new(0.0, speed));
        ctx.request_repaint();
    }
}

/// Extracts and decodes `<title>...</title>` from an HTML document.
pub fn extract_html_title(html: &str) -> Option<String> {
    let lower = html.to_ascii_lowercase();
    let open_pos = lower.find("<title")?;
    let after_open = &html[open_pos..];
    let gt_rel = after_open.find('>')?;
    let content_start = open_pos + gt_rel + 1;
    let close_rel = lower[content_start..].find("</title")?;
    let raw_title = &html[content_start..content_start + close_rel];
    let decoded = decode_basic_html_entities(raw_title);
    let collapsed = decoded.split_whitespace().collect::<Vec<_>>().join(" ");
    let trimmed = collapsed.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.chars().take(120).collect())
    }
}

pub fn decode_basic_html_entities(raw: &str) -> String {
    raw.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&mdash;", "—")
        .replace("&ndash;", "–")
        .replace("&nbsp;", " ")
        .replace("&#8211;", "–")
        .replace("&#8212;", "—")
}

/// Clean human-friendly fallback title for an HTML URL or local `.html` file when `<title>` is not yet loaded.
pub fn fallback_title_from_url(address: &str) -> String {
    let trimmed = address.trim();
    if let Ok(u) = url::Url::parse(trimmed) {
        if u.scheme() == "file" {
            if let Ok(p) = u.to_file_path() {
                if let Some(stem) = p.file_stem().and_then(|s| s.to_str()) {
                    if !stem.is_empty() {
                        return stem.replace(['_', '-'], " ");
                    }
                }
            }
        } else if let Some(host) = u.host_str() {
            let clean_host = host.strip_prefix("www.").unwrap_or(host);
            let path = u.path().trim_matches('/');
            if path.is_empty() {
                return clean_host.to_string();
            } else {
                let seg = path.rsplit('/').next().unwrap_or(path);
                let clean_seg = seg
                    .trim_end_matches(".html")
                    .trim_end_matches(".htm")
                    .replace(['_', '-'], " ");
                if clean_seg.is_empty() || clean_seg.eq_ignore_ascii_case("index") {
                    return clean_host.to_string();
                }
                return format!("{} — {}", clean_host, clean_seg);
            }
        }
    }
    PathBuf::from(trimmed)
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
        .unwrap_or_else(|| trimmed.to_string())
}

// ============================================================================
// RIGHT-CLICK CONTEXT MENU ACTIONS & SELECTABLE TEXT HELPERS
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PageContextAction {
    None,
    CopySelection,
    CutSelection,
    Print,
    SaveAs,
    Back,
    Forward,
    Reload,
    SelectAllPage,
    PasteIntoPage(String),
    Toast(String),
}

fn read_clipboard_text() -> Option<String> {
    arboard::Clipboard::new()
        .ok()
        .and_then(|mut cb| cb.get_text().ok())
        .filter(|s| !s.is_empty())
}

pub fn write_clipboard_text(ctx: &egui::Context, text: &str) {
    ctx.copy_text(text.to_string());
    if let Ok(mut cb) = arboard::Clipboard::new() {
        let _ = cb.set_text(text.to_string());
    }
}

fn char_to_byte_idx(s: &str, char_idx: usize) -> usize {
    s.char_indices()
        .nth(char_idx)
        .map(|(b, _)| b)
        .unwrap_or(s.len())
}

/// Attaches a full 9-action right-click context menu (`Copy`, `Cut`, `Paste`, `Select All`,
/// `Print`, `Save As`, `Back`, `Forward`, `Reload`) to any `egui::TextEdit` widget, accurately
/// operating on the highlighted character range (`CCursorRange`) when a substring is selected!
#[allow(clippy::too_many_arguments)]
pub fn attach_rich_text_edit_context_menu(
    ctx: &egui::Context,
    resp: &egui::Response,
    text: &mut String,
    single_line: bool,
    can_go_back: bool,
    can_go_forward: bool,
    menu_open_flag: &mut bool,
) -> PageContextAction {
    let mut action = PageContextAction::None;
    let saved_sel_id = resp.id.with("__saved_ctx_sel_range");
    let was_menu_open_id = resp.id.with("__ctx_was_open");
    let menu_open = resp.context_menu_opened();
    let was_menu_open = ctx
        .data(|d| d.get_temp::<bool>(was_menu_open_id))
        .unwrap_or(false);
    let current_live_sel = egui::text_edit::TextEditState::load(ctx, resp.id)
        .and_then(|st| st.cursor.char_range())
        .map(|r| {
            let a = r.primary.index.min(r.secondary.index);
            let b = r.primary.index.max(r.secondary.index);
            (a, b)
        });
    let sec_active = ctx.input(|i| {
        i.pointer.secondary_pressed()
            || i.pointer.secondary_down()
            || i.pointer.secondary_released()
            || i.pointer.secondary_clicked()
    });
    if !sec_active && !menu_open {
        if let Some((a, b)) = current_live_sel.filter(|(a, b)| b > a) {
            ctx.data_mut(|d| d.insert_temp(saved_sel_id, (a, b)));
        }
    }
    let primary_click_in_editor =
        ctx.input(|i| i.pointer.primary_pressed()) && resp.hovered() && !menu_open;
    if sec_active || menu_open || (was_menu_open && !menu_open && !primary_click_in_editor) {
        // Keep focus on the TextEdit and restore the highlight that was active right before
        // right-clicking so the blue selection highlight never disappears while the context menu is open!
        ctx.memory_mut(|m| m.request_focus(resp.id));
        if let Some((a, b)) = ctx
            .data(|d| d.get_temp::<(usize, usize)>(saved_sel_id))
            .or_else(|| current_live_sel.filter(|(a, b)| b > a))
        {
            let max_c = text.chars().count();
            let ca = a.min(max_c);
            let cb = b.min(max_c);
            if cb > ca {
                if let Some(mut st) = egui::text_edit::TextEditState::load(ctx, resp.id) {
                    st.cursor.set_char_range(Some(egui::text::CCursorRange::two(
                        egui::text::CCursor::new(ca),
                        egui::text::CCursor::new(cb),
                    )));
                    st.store(ctx, resp.id);
                }
            }
        }
    } else if primary_click_in_editor {
        ctx.data_mut(|d| d.remove::<(usize, usize)>(saved_sel_id));
    }
    ctx.data_mut(|d| d.insert_temp(was_menu_open_id, menu_open));

    let menu_resp = resp.context_menu(|ui| {
        *menu_open_flag = true;
        ui.set_min_width(185.0);

        let sel_range = egui::text_edit::TextEditState::load(ctx, resp.id)
            .and_then(|st| st.cursor.char_range())
            .map(|r| {
                let a = r.primary.index.min(r.secondary.index);
                let b = r.primary.index.max(r.secondary.index);
                (a, b)
            })
            .filter(|(a, b)| b > a)
            .or_else(|| ctx.data(|d| d.get_temp::<(usize, usize)>(saved_sel_id)));
        let has_highlight = sel_range.map(|(a, b)| b > a).unwrap_or(false);

        if has_highlight {
            if let Some((a, b)) = sel_range {
                let max_c = text.chars().count();
                let ba = char_to_byte_idx(text, a.min(max_c));
                let bb = char_to_byte_idx(text, b.min(max_c));
                if bb > ba {
                    let preview: String = text[ba..bb].chars().take(28).collect();
                    let suffix = if text[ba..bb].chars().count() > 28 { "…" } else { "" };
                    ui.label(
                        egui::RichText::new(format!("Selected: \"{}{}\"", preview.replace('\n', " "), suffix))
                            .size(10.5)
                            .color(egui::Color32::from_rgb(125, 211, 252)),
                    );
                }
            }
        }
        if ui
            .button(if has_highlight {
                i18n::tr("📄 Copy Highlighted")
            } else {
                i18n::tr("📄 Copy")
            })
            .clicked()
        {
            let max_c = text.chars().count();
            if let Some((a, b)) = sel_range
                .map(|(a, b)| (a.min(max_c), b.min(max_c)))
                .filter(|(a, b)| b > a)
            {
                let ba = char_to_byte_idx(text, a);
                let bb = char_to_byte_idx(text, b);
                write_clipboard_text(ctx, &text[ba..bb]);
            } else {
                write_clipboard_text(ctx, text);
            }
            ui.close_menu();
        }

        if ui
            .button(if has_highlight {
                i18n::tr("✂ Cut Highlighted")
            } else {
                i18n::tr("✂ Cut")
            })
            .clicked()
        {
            let max_c = text.chars().count();
            if let Some((a, b)) = sel_range
                .map(|(a, b)| (a.min(max_c), b.min(max_c)))
                .filter(|(a, b)| b > a)
            {
                let ba = char_to_byte_idx(text, a);
                let bb = char_to_byte_idx(text, b);
                write_clipboard_text(ctx, &text[ba..bb]);
                text.replace_range(ba..bb, "");
                if let Some(mut st) = egui::text_edit::TextEditState::load(ctx, resp.id) {
                    let c = egui::text::CCursor::new(a);
                    st.cursor.set_char_range(Some(egui::text::CCursorRange::one(c)));
                    st.store(ctx, resp.id);
                }
                ctx.data_mut(|d| d.remove::<(usize, usize)>(saved_sel_id));
            } else {
                write_clipboard_text(ctx, text);
                text.clear();
                ctx.data_mut(|d| d.remove::<(usize, usize)>(saved_sel_id));
            }
            resp.request_focus();
            ui.close_menu();
        }

        if ui.button(i18n::tr("📋 Paste")).clicked() {
            if let Some(clip) = read_clipboard_text() {
                let cleaned = if single_line {
                    clip.lines().next().unwrap_or("").trim().to_string()
                } else {
                    clip
                };
                if let Some((a, b)) = sel_range {
                    let ba = char_to_byte_idx(text, a);
                    let bb = char_to_byte_idx(text, b);
                    text.replace_range(ba..bb, &cleaned);
                    let new_cursor = a + cleaned.chars().count();
                    if let Some(mut st) = egui::text_edit::TextEditState::load(ctx, resp.id) {
                        let c = egui::text::CCursor::new(new_cursor);
                        st.cursor.set_char_range(Some(egui::text::CCursorRange::one(c)));
                        st.store(ctx, resp.id);
                    }
                } else {
                    text.push_str(&cleaned);
                }
                resp.request_focus();
            }
            ui.close_menu();
        }

        if ui.button(i18n::tr("☑ Select All")).clicked() {
            let total_chars = text.chars().count();
            if let Some(mut st) = egui::text_edit::TextEditState::load(ctx, resp.id) {
                st.cursor.set_char_range(Some(egui::text::CCursorRange::two(
                    egui::text::CCursor::new(0),
                    egui::text::CCursor::new(total_chars),
                )));
                st.store(ctx, resp.id);
            }
            resp.request_focus();
            ui.close_menu();
        }

        ui.separator();

        if ui.button(i18n::tr("🖨 Print…")).clicked() {
            action = PageContextAction::Print;
            ui.close_menu();
        }
        if ui.button(i18n::tr("💾 Save As…")).clicked() {
            action = PageContextAction::SaveAs;
            ui.close_menu();
        }

        ui.separator();

        if ui
            .add_enabled(can_go_back, egui::Button::new(i18n::tr("← Back")))
            .clicked()
        {
            action = PageContextAction::Back;
            ui.close_menu();
        }
        if ui
            .add_enabled(can_go_forward, egui::Button::new(i18n::tr("→ Forward")))
            .clicked()
        {
            action = PageContextAction::Forward;
            ui.close_menu();
        }
        if ui.button(i18n::tr("⟳ Reload")).clicked() {
            action = PageContextAction::Reload;
            ui.close_menu();
        }
    });
    if menu_resp.is_some() {
        *menu_open_flag = true;
    }
    let menu_open_now = resp.context_menu_opened();
    if sec_active || menu_open_now {
        ctx.memory_mut(|m| m.request_focus(resp.id));
    }
    action
}

/// Attaches the 9-action right-click context menu (`Copy`, `Cut`, `Paste`, `Select All`, `Print`,
/// `Save As`, `Back`, `Forward`, `Reload`) to selectable webpage text labels or page canvas!
#[allow(clippy::too_many_arguments)]
pub fn attach_page_text_context_menu(
    ctx: &egui::Context,
    resp: &egui::Response,
    fallback_text: &str,
    can_go_back: bool,
    can_go_forward: bool,
    menu_open_flag: &mut bool,
) -> PageContextAction {
    let mut action = PageContextAction::None;
    let menu_resp = resp.context_menu(|ui| {
        *menu_open_flag = true;
        ui.set_min_width(185.0);

        if ui.button("📄 Copy").clicked() {
            // Trigger egui's LabelSelection Copy event if user dragged a highlight, and ensure fallback copy
            if !fallback_text.trim().is_empty() {
                write_clipboard_text(ctx, fallback_text);
            }
            ctx.input_mut(|i| i.events.push(egui::Event::Copy));
            action = PageContextAction::Toast("📋 Copied text to clipboard".to_string());
            ui.close_menu();
        }

        if ui.button("✂ Cut").clicked() {
            if !fallback_text.trim().is_empty() {
                write_clipboard_text(ctx, fallback_text);
            }
            ctx.input_mut(|i| i.events.push(egui::Event::Cut));
            action = PageContextAction::Toast(
                "✂ Copied selection (open ⊞ IDE or </> Studio to edit page source)".to_string(),
            );
            ui.close_menu();
        }

        if ui.button(i18n::tr("📋 Paste")).clicked() {
            if let Some(clip) = read_clipboard_text() {
                action = PageContextAction::PasteIntoPage(clip);
            }
            ui.close_menu();
        }

        if ui.button(i18n::tr("☑ Select All")).clicked() {
            action = PageContextAction::SelectAllPage;
            ui.close_menu();
        }

        ui.separator();

        if ui.button(i18n::tr("🖨 Print…")).clicked() {
            action = PageContextAction::Print;
            ui.close_menu();
        }
        if ui.button(i18n::tr("💾 Save As…")).clicked() {
            action = PageContextAction::SaveAs;
            ui.close_menu();
        }

        ui.separator();

        if ui
            .add_enabled(can_go_back, egui::Button::new(i18n::tr("← Back")))
            .clicked()
        {
            action = PageContextAction::Back;
            ui.close_menu();
        }
        if ui
            .add_enabled(can_go_forward, egui::Button::new(i18n::tr("→ Forward")))
            .clicked()
        {
            action = PageContextAction::Forward;
            ui.close_menu();
        }
        if ui.button(i18n::tr("⟳ Reload")).clicked() {
            action = PageContextAction::Reload;
            ui.close_menu();
        }
    });
    if menu_resp.is_some() {
        *menu_open_flag = true;
    }
    action
}

/// Renders a non-intrusive floating right-click context menu when the user right-clicks anywhere on
/// the `.space` page canvas without stealing left-clicks or hovers from interactive buttons underneath!
pub fn render_floating_page_context_menu(
    ctx: &egui::Context,
    pos_slot: &mut Option<egui::Pos2>,
    can_go_back: bool,
    can_go_forward: bool,
) -> PageContextAction {
    // If any widget's native egui context menu (`Response::context_menu`) or popup is open,
    // immediately dismiss the floating page menu so two menus never appear simultaneously!
    if egui::menu::BarState::load(ctx, egui::Id::new("__egui::context_menu")).is_some()
        || ctx.memory(|m| m.any_popup_open())
    {
        *pos_slot = None;
        return PageContextAction::None;
    }

    let Some(anchor_pos) = *pos_slot else {
        return PageContextAction::None;
    };
    let mut action = PageContextAction::None;
    let mut close_menu = false;

    let screen = ctx.screen_rect();
    let clamped_pos = egui::Pos2::new(
        anchor_pos.x.clamp(screen.left() + 8.0, (screen.right() - 210.0).max(8.0)),
        anchor_pos.y.clamp(screen.top() + 8.0, (screen.bottom() - 260.0).max(8.0)),
    );

    let area_resp = egui::Area::new(egui::Id::new("space_page_bg_context_menu"))
        .order(egui::Order::Foreground)
        .fixed_pos(clamped_pos)
        .show(ctx, |ui| {
            egui::Frame::popup(ui.style())
                .inner_margin(egui::Margin::symmetric(8.0, 6.0))
                .show(ui, |ui| {
                    ui.set_min_width(185.0);
                    if ui.button(i18n::tr("📄 Copy")).clicked() {
                        action = PageContextAction::CopySelection;
                        close_menu = true;
                    }
                    if ui.button(i18n::tr("✂ Cut")).clicked() {
                        action = PageContextAction::CutSelection;
                        close_menu = true;
                    }
                    if ui.button(i18n::tr("📋 Paste")).clicked() {
                        if let Some(clip) = read_clipboard_text() {
                            action = PageContextAction::PasteIntoPage(clip);
                        }
                        close_menu = true;
                    }
                    if ui.button(i18n::tr("☑ Select All")).clicked() {
                        action = PageContextAction::SelectAllPage;
                        close_menu = true;
                    }
                    ui.separator();
                    if ui.button("🖨 Print…").clicked() {
                        action = PageContextAction::Print;
                        close_menu = true;
                    }
                    if ui.button("💾 Save As…").clicked() {
                        action = PageContextAction::SaveAs;
                        close_menu = true;
                    }
                    ui.separator();
                    if ui
                        .add_enabled(can_go_back, egui::Button::new("← Back"))
                        .clicked()
                    {
                        action = PageContextAction::Back;
                        close_menu = true;
                    }
                    if ui
                        .add_enabled(can_go_forward, egui::Button::new("→ Forward"))
                        .clicked()
                    {
                        action = PageContextAction::Forward;
                        close_menu = true;
                    }
                    if ui.button("⟳ Reload").clicked() {
                        action = PageContextAction::Reload;
                        close_menu = true;
                    }
                });
        });

    if close_menu
        || ctx.input(|i| i.key_pressed(egui::Key::Escape))
        || (ctx.input(|i| i.pointer.button_clicked(egui::PointerButton::Primary))
            && ctx
                .input(|i| i.pointer.interact_pos())
                .map(|p| !area_resp.response.rect.contains(p))
                .unwrap_or(false))
    {
        *pos_slot = None;
    }

    action
}

// ============================================================================
// PRINTABLE HTML SHEET GENERATOR FOR .SPACE & WEB DOCUMENTS
// ============================================================================

fn html_escape_print(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Converts inline SML rich-text tags (`[b]`, `[i]`, `[u]`, `[sub]`, `[sup]`,
/// `[color=...]`, `[font=...]`, `[size=...]`, `[label](href)`) to clean styled HTML.
fn render_inline_rich_html(text: &str) -> String {
    let mut out = String::new();
    for run in crate::parser::parse_inline_rich_text(text) {
        if run.text.is_empty() {
            continue;
        }
        let mut inner = html_escape_print(&run.text);
        if run.bold {
            inner = format!("<strong>{}</strong>", inner);
        }
        if run.italic {
            inner = format!("<em>{}</em>", inner);
        }
        if run.underline && run.href.is_none() {
            inner = format!("<u>{}</u>", inner);
        }
        if run.subscript {
            inner = format!("<sub>{}</sub>", inner);
        }
        if run.superscript {
            inner = format!("<sup>{}</sup>", inner);
        }
        let mut style = String::new();
        if let Some(c) = &run.color {
            style.push_str(&format!("color:{};", html_escape_print(c)));
        }
        if let Some(f) = &run.font {
            style.push_str(&format!("font-family:{},sans-serif;", html_escape_print(f)));
        }
        if let Some(sz) = run.size {
            style.push_str(&format!("font-size:{:.0}px;", sz));
        }
        if let Some(href) = &run.href {
            if style.is_empty() {
                out.push_str(&format!("<a href=\"{}\">{}</a>", html_escape_print(href), inner));
            } else {
                out.push_str(&format!(
                    "<a href=\"{}\" style=\"{}\">{}</a>",
                    html_escape_print(href),
                    style,
                    inner
                ));
            }
        } else if !style.is_empty() {
            out.push_str(&format!("<span style=\"{}\">{}</span>", style, inner));
        } else {
            out.push_str(&inner);
        }
    }
    out
}

/// Strips inline rich-text tags into clean readable plain text.
fn strip_inline_rich_tags(text: &str) -> String {
    let mut out = String::new();
    for run in crate::parser::parse_inline_rich_text(text) {
        out.push_str(&run.text);
    }
    out
}

/// Extracts clean, human-readable text from raw HTML (stripping `<script>`, `<style>`,
/// `<noscript>`, `<svg>`, comments, and HTML tags) so printing a web page NEVER dumps raw code!
pub fn extract_readable_text_from_html(html: &str) -> String {
    let trimmed = html.trim();
    if !trimmed.contains('<') || !trimmed.contains('>') {
        return trimmed.to_string();
    }
    let lower = trimmed.to_ascii_lowercase();
    let bytes = trimmed.as_bytes();
    let mut out = String::with_capacity(trimmed.len() / 2);
    let mut i = 0usize;

    while i < bytes.len() {
        if bytes[i] == b'<' {
            // Skip HTML comments <!-- ... -->
            if trimmed[i..].starts_with("<!--") {
                if let Some(end) = trimmed[i + 4..].find("-->") {
                    i += 4 + end + 3;
                    continue;
                } else {
                    break;
                }
            }
            // Skip <script>, <style>, <noscript>, <svg>, <head> blocks entirely
            let mut skipped_block = false;
            for tag in ["script", "style", "noscript", "svg", "head"] {
                let open_pat = format!("<{}", tag);
                if lower[i..].starts_with(&open_pat) {
                    let next_ch = bytes.get(i + open_pat.len()).copied().unwrap_or(b' ');
                    if next_ch == b'>' || next_ch.is_ascii_whitespace() || next_ch == b'/' {
                        let close_pat = format!("</{}>", tag);
                        if let Some(end) = lower[i..].find(&close_pat) {
                            i += end + close_pat.len();
                        } else {
                            i = bytes.len();
                        }
                        skipped_block = true;
                        break;
                    }
                }
            }
            if skipped_block {
                continue;
            }
            // Find end of tag
            if let Some(gt) = trimmed[i..].find('>') {
                let tag_inner = lower[i + 1..i + gt].trim();
                let tag_name = tag_inner
                    .trim_start_matches('/')
                    .split_whitespace()
                    .next()
                    .unwrap_or("");
                if matches!(
                    tag_name,
                    "p" | "div" | "br" | "hr" | "li" | "tr" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6"
                        | "section" | "article" | "header" | "footer" | "blockquote"
                ) {
                    if !out.ends_with('\n') {
                        out.push('\n');
                    }
                    if tag_name == "li" && !tag_inner.starts_with('/') {
                        out.push_str("• ");
                    }
                }
                i += gt + 1;
                continue;
            }
        }
        let ch = trimmed[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }

    let decoded = out
        .replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'");

    let mut clean_lines = Vec::new();
    let mut prev_blank = false;
    for raw_line in decoded.lines() {
        let line: String = raw_line.split_whitespace().collect::<Vec<_>>().join(" ");
        if line.is_empty() {
            if !prev_blank && !clean_lines.is_empty() {
                clean_lines.push(String::new());
                prev_blank = true;
            }
        } else {
            clean_lines.push(line);
            prev_blank = false;
        }
    }
    clean_lines.join("\n").trim().to_string()
}

fn node_inline_text_css(node: &SmlNode) -> String {
    let mut css = String::new();
    if let Some(a) = node.raw_prop_clean("align") {
        let norm = match a.trim().to_ascii_lowercase().as_str() {
            "centre" | "center" => "center",
            "right" => "right",
            "justify" | "justified" => "justify",
            _ => "left",
        };
        css.push_str(&format!("text-align:{};", norm));
    }
    if let Some(c) = node.attr_or_prop("color") {
        css.push_str(&format!("color:{};", html_escape_print(c)));
    }
    if let Some(f) = node.raw_prop_clean("font") {
        css.push_str(&format!("font-family:{},sans-serif;", html_escape_print(&f)));
    }
    if let Some(sz) = node.f32_prop("size") {
        css.push_str(&format!("font-size:{:.0}px;", sz.clamp(8.0, 96.0)));
    }
    if node.bool_prop("bold", false)
        || node
            .raw_prop_clean("weight")
            .map(|w| w.eq_ignore_ascii_case("bold"))
            .unwrap_or(false)
    {
        css.push_str("font-weight:700;");
    }
    if node.bool_prop("italic", false) {
        css.push_str("font-style:italic;");
    }
    if node.bool_prop("underline", false) {
        css.push_str("text-decoration:underline;");
    }
    css
}

fn resolve_print_image_src(raw_src: &str, doc_address: &str) -> Option<String> {
    let s = raw_src.trim().trim_matches('"').trim_matches('\'');
    if s.is_empty() {
        return None;
    }
    if s.starts_with("data:") || s.starts_with("http://") || s.starts_with("https://") {
        return Some(s.to_string());
    }
    // Resolve relative paths against remote http(s) page address (e.g. https://michaelsaxon.com/index.sml)
    let addr = doc_address.trim();
    if addr.starts_with("http://") || addr.starts_with("https://") {
        if let Ok(base) = url::Url::parse(addr) {
            if let Ok(joined) = base.join(s) {
                return Some(joined.to_string());
            }
        }
    }
    // Resolve local file path and inline as a data URI so WKWebView & Save-as-PDF always display it!
    let mut candidates: Vec<PathBuf> = Vec::new();
    let direct = PathBuf::from(s);
    if direct.is_absolute() {
        candidates.push(direct);
    } else {
        if let Ok(cwd) = std::env::current_dir() {
            candidates.push(cwd.join(s));
        }
        if let Ok(exe) = std::env::current_exe() {
            if let Some(exe_dir) = exe.parent() {
                candidates.push(exe_dir.join(s));
                if let Some(contents_dir) = exe_dir.parent() {
                    candidates.push(contents_dir.join("Resources").join(s));
                }
            }
        }
    }
    for path in candidates {
        if let Ok(bytes) = std::fs::read(&path) {
            // Skip huge multi-megabyte raw assets to keep print HTML snappy
            if bytes.is_empty() || bytes.len() > 8 * 1024 * 1024 {
                continue;
            }
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            let mime = match ext.as_str() {
                "png" => "image/png",
                "gif" => "image/gif",
                "webp" => "image/webp",
                "svg" => "image/svg+xml",
                _ => "image/jpeg",
            };
            use base64::Engine as _;
            let b64 = base64::engine::general_purpose::STANDARD.encode(&bytes);
            return Some(format!("data:{};base64,{}", mime, b64));
        }
    }
    None
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrintContentMode {
    /// Faithful 12-column page layout with cards, banners, and pictures.
    PageLayout,
    /// Full-width stacked reading flow with pictures.
    TextAndPictures,
    /// Clean unformatted plain text only (no boxes, no borders, no pictures).
    CleanPlainText,
}

fn collect_printable_html_from_node(
    node: &SmlNode,
    out: &mut String,
    doc_address: &str,
    mode: PrintContentMode,
    inside_grid: bool,
) {
    if node.kind.starts_with('@') || node.bool_prop("hidden", false) {
        return;
    }
    let include_images = mode != PrintContentMode::CleanPlainText;
    let use_grid = mode == PrintContentMode::PageLayout;
    let span_css = if use_grid && inside_grid {
        let sp = node.span().clamp(1, 12);
        format!("grid-column: span {};", sp)
    } else {
        String::new()
    };

    // Pure unformatted Clean Plain Text mode: no boxes, no borders, no nav/buttons, no pictures!
    if mode == PrintContentMode::CleanPlainText {
        if matches!(
            node.kind.as_str(),
            "navbar" | "nav" | "nav_link" | "button" | "rollover_button" | "pic_button"
                | "badge" | "tag" | "divider" | "hr" | "image" | "img" | "picture"
                | "sticker" | "image_map" | "hotspot" | "video" | "spacer"
        ) {
            return;
        }
        if let Some(t) = &node.title {
            let clean_t = strip_inline_rich_tags(t).trim().to_string();
            if !clean_t.is_empty() && !matches!(node.kind.as_str(), "space" | "grid") {
                let tag = if matches!(node.kind.as_str(), "h1" | "banner" | "hero") {
                    "h2"
                } else {
                    "h3"
                };
                out.push_str(&format!("<{}>{}</{}>\n", tag, html_escape_print(&clean_t), tag));
            }
        }
        if let Some(hl) = node
            .raw_prop_clean("headline")
            .or_else(|| node.raw_prop_clean("subtitle"))
        {
            let clean_hl = strip_inline_rich_tags(&hl).trim().to_string();
            if !clean_hl.is_empty() {
                out.push_str(&format!("<p><strong>{}</strong></p>\n", html_escape_print(&clean_hl)));
            }
        }
        for p in &node.body_text {
            let clean_p = strip_inline_rich_tags(p).trim().to_string();
            if !clean_p.is_empty() {
                out.push_str(&format!("<p>{}</p>\n", html_escape_print(&clean_p)));
            }
        }
        if let Some(notes) = node.raw_prop_clean("notes") {
            let clean_n = strip_inline_rich_tags(&notes).trim().to_string();
            if !clean_n.is_empty() {
                out.push_str(&format!("<p>{}</p>\n", html_escape_print(&clean_n)));
            }
        }
        for child in &node.children {
            if child.kind != "slide" {
                collect_printable_html_from_node(child, out, doc_address, mode, false);
            }
        }
        return;
    }

    match node.kind.as_str() {
        "grid" => {
            if use_grid {
                let cols = node.f32_prop("columns").unwrap_or(12.0).clamp(1.0, 12.0) as usize;
                let gap = node.f32_prop("gap").unwrap_or(16.0).clamp(6.0, 32.0);
                out.push_str(&format!(
                    "<div style=\"display:grid;grid-template-columns:repeat({},minmax(0,1fr));gap:{:.0}px;align-items:start;width:100%;\">\n",
                    cols, gap
                ));
                for child in &node.children {
                    collect_printable_html_from_node(child, out, doc_address, mode, true);
                }
                out.push_str("</div>\n");
            } else {
                out.push_str("<div class=\"print-flow\">\n");
                for child in &node.children {
                    collect_printable_html_from_node(child, out, doc_address, mode, false);
                }
                out.push_str("</div>\n");
            }
            return;
        }
        "row" | "col" => {
            out.push_str("<div class=\"print-flow\">\n");
            for child in &node.children {
                collect_printable_html_from_node(child, out, doc_address, mode, false);
            }
            out.push_str("</div>\n");
            return;
        }
        "navbar" | "nav" => {
            let bg = node
                .attr_or_prop("background")
                .map(html_escape_print)
                .unwrap_or_else(|| "#f8fafc".into());
            let bc = node
                .attr_or_prop("border_color")
                .map(html_escape_print)
                .unwrap_or_else(|| "#cbd5e1".into());
            let align = node
                .raw_prop_clean("align")
                .unwrap_or_else(|| "center".into())
                .to_ascii_lowercase();
            let jc = match align.as_str() {
                "left" => "flex-start",
                "right" => "flex-end",
                _ => "center",
            };
            out.push_str(&format!(
                "<nav style=\"display:flex;flex-wrap:wrap;gap:14px;align-items:center;justify-content:{};background:{};border:1px solid {};border-radius:8px;padding:10px 16px;margin-bottom:14px;\">\n",
                jc, bg, bc
            ));
            if let Some(brand) = &node.title {
                if !brand.trim().is_empty() {
                    let col = node
                        .attr_or_prop("color")
                        .map(html_escape_print)
                        .unwrap_or_else(|| "#0f172a".into());
                    out.push_str(&format!(
                        "<strong style=\"color:{};margin-right:8px;\">{}</strong>",
                        col,
                        html_escape_print(brand)
                    ));
                }
            }
            for child in &node.children {
                if let Some(t) = &child.title {
                    let lc = child
                        .attr_or_prop("color")
                        .or_else(|| node.attr_or_prop("link_color"))
                        .map(html_escape_print)
                        .unwrap_or_else(|| "#1d4ed8".into());
                    out.push_str(&format!(
                        "<span style=\"color:{};font-size:13.5px;\">{}</span>",
                        lc,
                        html_escape_print(t)
                    ));
                }
            }
            out.push_str("</nav>\n");
            return;
        }
        "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "heading" => {
            let tag = match node.kind.as_str() {
                "h1" => "h1",
                "h2" | "heading" => "h2",
                "h3" => "h3",
                "h4" => "h4",
                "h5" => "h5",
                _ => "h6",
            };
            let mut css = node_inline_text_css(node);
            if let Some(bg) = node.attr_or_prop("background") {
                css.push_str(&format!(
                    "background:{};padding:10px 14px;border-radius:6px;",
                    html_escape_print(bg)
                ));
            }
            if let Some(bc) = node.attr_or_prop("border_color") {
                css.push_str(&format!("border:1px solid {};", html_escape_print(bc)));
            }
            let raw = node
                .title
                .clone()
                .filter(|t| !t.trim().is_empty())
                .unwrap_or_else(|| node.plain_text());
            out.push_str(&format!(
                "<{} style=\"{}\">{}</{}>\n",
                tag,
                css,
                render_inline_rich_html(&raw),
                tag
            ));
            return;
        }
        "p" | "text" => {
            let css = node_inline_text_css(node);
            let raw = if !node.body_text.is_empty() {
                node.body_text.join("\n")
            } else {
                node.plain_text()
            };
            if !raw.trim().is_empty() {
                out.push_str(&format!(
                    "<p style=\"{}\">{}</p>\n",
                    css,
                    render_inline_rich_html(&raw)
                ));
            }
            return;
        }
        "divider" | "hr" => {
            out.push_str("<hr style=\"border:none;border-top:1px solid #cbd5e1;margin:12px 0;\"/>\n");
            return;
        }
        "button" | "rollover_button" => {
            let lbl = node.title.clone().unwrap_or_else(|| node.plain_text());
            let bg = node
                .attr_or_prop("background")
                .map(html_escape_print)
                .unwrap_or_else(|| "#1e293b".into());
            let fg = node
                .attr_or_prop("color")
                .map(html_escape_print)
                .unwrap_or_else(|| "#ffffff".into());
            let bc = node
                .attr_or_prop("border_color")
                .map(html_escape_print)
                .unwrap_or_else(|| "#94a3b8".into());
            out.push_str(&format!(
                "<span style=\"display:inline-block;margin:4px 6px 4px 0;padding:6px 14px;border-radius:6px;background:{};color:{};border:1px solid {};font-weight:600;font-size:13px;\">{}</span>\n",
                bg,
                fg,
                bc,
                html_escape_print(&lbl)
            ));
            return;
        }
        "badge" | "tag" => {
            let lbl = node.title.clone().unwrap_or_else(|| node.plain_text());
            let bg = node
                .attr_or_prop("background")
                .map(html_escape_print)
                .unwrap_or_else(|| "#d4af37".into());
            let fg = node
                .attr_or_prop("color")
                .map(html_escape_print)
                .unwrap_or_else(|| "#0f172a".into());
            out.push_str(&format!(
                "<div style=\"margin:4px 0;\"><span style=\"display:inline-block;padding:3px 10px;border-radius:99px;background:{};color:{};font-size:11.5px;font-weight:700;\">{}</span></div>\n",
                bg,
                fg,
                html_escape_print(&lbl)
            ));
            return;
        }
        "banner" => {
            let align = node
                .raw_prop_clean("align")
                .unwrap_or_else(|| "left".into())
                .to_ascii_lowercase();
            let rad = node.f32_prop("radius").unwrap_or(10.0);
            out.push_str(&format!(
                "<section class=\"print-card\" style=\"{}text-align:{};border-radius:{:.0}px;\">\n",
                span_css, align, rad
            ));
            if include_images {
                if let Some(raw_src) = node.clean_prop("src") {
                    if let Some(resolved) = resolve_print_image_src(&raw_src, doc_address) {
                        out.push_str(&format!(
                            "<img src=\"{}\" alt=\"{}\" style=\"width:100%;max-height:240px;object-fit:cover;border-radius:8px;margin-bottom:10px;display:block;\"/>\n",
                            html_escape_print(&resolved),
                            html_escape_print(node.title.as_deref().unwrap_or("Banner"))
                        ));
                    }
                }
            }
            if let Some(t) = &node.title {
                if !t.trim().is_empty() {
                    out.push_str(&format!(
                        "<h2 style=\"margin:0 0 6px 0;\">{}</h2>\n",
                        render_inline_rich_html(t)
                    ));
                }
            }
            if let Some(sub) = node.raw_prop_clean("subtitle") {
                if !sub.trim().is_empty() {
                    out.push_str(&format!(
                        "<p style=\"margin:0 0 8px 0;color:#475569;\">{}</p>\n",
                        render_inline_rich_html(&sub)
                    ));
                }
            }
            for p in &node.body_text {
                if !p.trim().is_empty() {
                    out.push_str(&format!("<p>{}</p>\n", render_inline_rich_html(p)));
                }
            }
            for child in &node.children {
                if child.kind != "slide" {
                    collect_printable_html_from_node(child, out, doc_address, mode, false);
                }
            }
            out.push_str("</section>\n");
            return;
        }
        "gallery" => {
            out.push_str(&format!("<section class=\"print-card\" style=\"{}\">\n", span_css));
            if let Some(t) = &node.title {
                if !t.trim().is_empty() {
                    out.push_str(&format!("<h3>{}</h3>\n", render_inline_rich_html(t)));
                }
            }
            if include_images {
                out.push_str("<div style=\"display:grid;grid-template-columns:repeat(auto-fill,minmax(190px,1fr));gap:12px;margin-top:8px;\">\n");
                for child in &node.children {
                    let cap = child
                        .title
                        .clone()
                        .or_else(|| child.raw_prop_clean("caption"))
                        .or_else(|| child.raw_prop_clean("alt"))
                        .unwrap_or_default();
                    let img_tag = child
                        .clean_prop("src")
                        .and_then(|s| resolve_print_image_src(&s, doc_address))
                        .map(|r| {
                            format!(
                                "<img src=\"{}\" alt=\"{}\" style=\"width:100%;height:150px;object-fit:cover;border-radius:6px;display:block;\"/>",
                                html_escape_print(&r),
                                html_escape_print(&cap)
                            )
                        })
                        .unwrap_or_default();
                    out.push_str(&format!(
                        "<figure style=\"margin:0;break-inside:avoid;\">{}{}</figure>\n",
                        img_tag,
                        if cap.is_empty() {
                            String::new()
                        } else {
                            format!("<figcaption style=\"font-size:12px;color:#475569;margin-top:4px;\">{}</figcaption>", html_escape_print(&cap))
                        }
                    ));
                }
                out.push_str("</div>\n");
            } else {
                for child in &node.children {
                    if let Some(cap) = child
                        .title
                        .clone()
                        .or_else(|| child.raw_prop_clean("caption"))
                    {
                        if !cap.trim().is_empty() {
                            out.push_str(&format!("<p>• {}</p>\n", render_inline_rich_html(&cap)));
                        }
                    }
                }
            }
            out.push_str("</section>\n");
            return;
        }
        "image" | "img" | "picture" | "sticker" | "image_map" | "pic_button" => {
            if include_images {
                if let Some(src) = node.clean_prop("src") {
                    if let Some(resolved) = resolve_print_image_src(&src, doc_address) {
                        let alt = node
                            .raw_prop_clean("alt")
                            .or_else(|| node.title.clone())
                            .unwrap_or_default();
                        out.push_str(&format!(
                            "<figure style=\"margin:10px 0;break-inside:avoid;\"><img src=\"{}\" alt=\"{}\" style=\"max-width:100%;max-height:360px;height:auto;border-radius:8px;display:block;\"/>{}</figure>\n",
                            html_escape_print(&resolved),
                            html_escape_print(&alt),
                            if alt.is_empty() {
                                String::new()
                            } else {
                                format!("<figcaption style=\"font-size:12px;color:#64748b;margin-top:4px;\">{}</figcaption>", html_escape_print(&alt))
                            }
                        ));
                    }
                }
            } else if let Some(t) = &node.title {
                if !t.trim().is_empty() {
                    out.push_str(&format!("<p>{}</p>\n", render_inline_rich_html(t)));
                }
            }
            return;
        }
        "deck" => {
            out.push_str(&format!("<section class=\"print-card\" style=\"{}\">\n", span_css));
            if let Some(t) = &node.title {
                if !t.trim().is_empty() {
                    out.push_str(&format!("<h3>{}</h3>\n", render_inline_rich_html(t)));
                }
            }
            for tr in &node.children {
                if let Some(tt) = &tr.title {
                    let dur = tr
                        .raw_prop_clean("duration")
                        .map(|d| format!(" ({})", d))
                        .unwrap_or_default();
                    let notes = tr
                        .raw_prop_clean("notes")
                        .map(|n| format!("<br/><small style=\"color:#475569;\">{}</small>", html_escape_print(&n)))
                        .unwrap_or_default();
                    out.push_str(&format!(
                        "<p style=\"margin:5px 0;\"><strong>{}</strong>{}{}</p>\n",
                        html_escape_print(tt),
                        html_escape_print(&dur),
                        notes
                    ));
                }
            }
            out.push_str("</section>\n");
            return;
        }
        _ => {}
    }

    let is_card = matches!(
        node.kind.as_str(),
        "card" | "panel" | "hero" | "section" | "article" | "blockquote"
    );
    if is_card {
        let mut box_css = format!("{}{}", span_css, node_inline_text_css(node));
        if let Some(rad) = node.f32_prop("radius") {
            box_css.push_str(&format!("border-radius:{:.0}px;", rad));
        }
        if node.kind == "blockquote" {
            box_css.push_str("border-left:4px solid #d4af37;font-style:italic;");
        }
        out.push_str(&format!("<section class=\"print-card\" style=\"{}\">\n", box_css));
        if include_images {
            if let Some(av) = node.clean_prop("avatar") {
                if let Some(resolved) = resolve_print_image_src(&av, doc_address) {
                    out.push_str(&format!(
                        "<img src=\"{}\" alt=\"Avatar\" style=\"width:68px;height:68px;object-fit:cover;border-radius:8px;float:left;margin:0 12px 8px 0;\"/>\n",
                        html_escape_print(&resolved)
                    ));
                }
            }
        }
    }
    if let Some(t) = &node.title {
        if !t.trim().is_empty() && !matches!(node.kind.as_str(), "space" | "button" | "link" | "a") {
            out.push_str(&format!("<h3>{}</h3>\n", render_inline_rich_html(t)));
        }
    }
    if let Some(hl) = node.raw_prop_clean("headline") {
        if !hl.trim().is_empty() {
            out.push_str(&format!("<h4>{}</h4>\n", render_inline_rich_html(&hl)));
        }
    }
    for p in &node.body_text {
        if !p.trim().is_empty() {
            out.push_str(&format!("<p>{}</p>\n", render_inline_rich_html(p)));
        }
    }
    for child in &node.children {
        collect_printable_html_from_node(child, out, doc_address, mode, false);
    }
    if is_card {
        out.push_str("<div style=\"clear:both;\"></div></section>\n");
    }
}

pub fn export_printable_html_and_open(
    title: &str,
    address: &str,
    ast: Option<&SmlNode>,
    raw_fallback: &str,
) -> Result<PathBuf, String> {
    export_printable_html_with_options(
        title,
        address,
        ast,
        raw_fallback,
        true,
        PrintContentMode::PageLayout,
        "A4",
        false,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn export_printable_html_with_options(
    title: &str,
    address: &str,
    ast: Option<&SmlNode>,
    raw_fallback: &str,
    include_header: bool,
    mode: PrintContentMode,
    paper_size: &str,
    landscape: bool,
) -> Result<PathBuf, String> {
    let mut body_html = String::new();
    if let Some(root) = ast {
        collect_printable_html_from_node(root, &mut body_html, address, mode, false);
    } else {
        let readable = extract_readable_text_from_html(raw_fallback);
        for para in readable.split('\n') {
            let p = para.trim();
            if !p.is_empty() {
                body_html.push_str(&format!("<p>{}</p>\n", html_escape_print(p)));
            }
        }
    }
    let safe_title = html_escape_print(title);
    let safe_addr = html_escape_print(address);
    let orient = if landscape { "landscape" } else { "portrait" };
    let header_block = if include_header {
        format!(
            "  <header class=\"meta\">\n    <h1>{}</h1>\n    <small>{}</small>\n  </header>\n",
            safe_title, safe_addr
        )
    } else {
        String::new()
    };

    let html = format!(
        r#"<!DOCTYPE html>
<html>
<head>
<meta charset="utf-8"/>
<title>{safe_title} — Print</title>
<style>
  @page {{ size: {paper_size} {orient}; margin: 16mm; }}
  * {{ box-sizing: border-box; }}
  body {{ font-family: -apple-system, BlinkMacSystemFont, "Helvetica Neue", Arial, sans-serif; color: #111827; max-width: 100%; margin: 0 auto; padding: 16px 24px; line-height: 1.55; -webkit-print-color-adjust: exact; print-color-adjust: exact; }}
  header.meta {{ border-bottom: 2px solid #cbd5e1; margin-bottom: 18px; padding-bottom: 10px; }}
  header.meta h1 {{ margin: 0 0 4px 0; font-size: 22px; }}
  header.meta small {{ color: #64748b; }}
  .print-flow {{ display: block; width: 100%; }}
  .print-card {{ width: 100%; border: 1px solid #d1d5db; background: #fdfaf2; border-radius: 10px; padding: 14px 18px; margin: 12px 0; }}
  h1, h2, h3, h4 {{ margin-top: 0.35em; margin-bottom: 0.35em; color: #0f172a; page-break-after: avoid; }}
  p {{ margin: 0.4em 0; }}
  img {{ max-width: 100%; page-break-inside: avoid; }}
  @media print {{ .no-print {{ display: none; }} body {{ padding: 0; }} }}
</style>
</head>
<body>
  <div class="no-print" style="margin-bottom:16px;">
    <button onclick="window.print()" style="padding:8px 16px;font-weight:bold;cursor:pointer;">🖨 Print Page</button>
  </div>
{header_block}  {body_html}
</body>
</html>"#
    );

    let out_path = std::env::temp_dir().join("space_browser_print_sheet.html");
    std::fs::write(&out_path, html.as_bytes()).map_err(|e| e.to_string())?;
    Ok(out_path)
}

fn collect_printable_plain_lines(
    node: &SmlNode,
    depth: usize,
    mode: PrintContentMode,
    out: &mut Vec<String>,
) {
    if node.kind.starts_with('@') || node.bool_prop("hidden", false) {
        return;
    }
    let is_plain = mode == PrintContentMode::CleanPlainText;
    let is_layout = mode == PrintContentMode::PageLayout;

    // In Clean Plain Text mode, omit navbars, buttons, badges, dividers, and pictures completely.
    if is_plain
        && matches!(
            node.kind.as_str(),
            "navbar" | "nav" | "nav_link" | "button" | "rollover_button" | "pic_button"
                | "badge" | "tag" | "divider" | "hr" | "image" | "img" | "picture"
                | "sticker" | "image_map" | "hotspot" | "video" | "spacer"
        )
    {
        return;
    }
    // In Text + Pictures mode, omit navbars/buttons/badges but show pictures inline.
    if mode == PrintContentMode::TextAndPictures
        && matches!(
            node.kind.as_str(),
            "navbar" | "nav" | "nav_link" | "button" | "rollover_button" | "badge" | "tag" | "spacer"
        )
    {
        return;
    }

    let indent = if is_plain {
        String::new()
    } else {
        "  ".repeat(depth.min(3))
    };

    // Show picture indicator in PageLayout and TextAndPictures modes so preview clearly reflects mode!
    if !is_plain {
        if let Some(src) = node.clean_prop("src") {
            if matches!(
                node.kind.as_str(),
                "banner" | "image" | "img" | "picture" | "sticker" | "image_map" | "pic_button" | "item"
            ) {
                let lbl = node
                    .title
                    .as_deref()
                    .filter(|s| !s.trim().is_empty())
                    .or_else(|| node.attr_or_prop("alt").filter(|s| !s.trim().is_empty()))
                    .unwrap_or(src.as_str());
                out.push(format!("{}[🖼 Picture: {}]", indent, strip_inline_rich_tags(lbl).trim()));
            }
        }
    }

    if let Some(t) = &node.title {
        let clean_t = strip_inline_rich_tags(t).trim().to_string();
        if !clean_t.is_empty() && !matches!(node.kind.as_str(), "space" | "grid") {
            if matches!(
                node.kind.as_str(),
                "h1" | "h2" | "h3" | "heading" | "banner" | "panel" | "card" | "hero" | "section" | "gallery" | "deck"
            ) {
                if !out.is_empty() {
                    out.push(String::new());
                }
                if is_layout && matches!(node.kind.as_str(), "panel" | "card" | "banner" | "gallery" | "deck") {
                    out.push(format!("{}[{} • {}/12] {}", indent, node.kind.to_uppercase(), node.span(), clean_t));
                } else {
                    out.push(format!("{}{}", indent, clean_t));
                }
            } else if is_plain {
                out.push(clean_t);
            } else {
                out.push(format!("{}• {}", indent, clean_t));
            }
        }
    }
    if let Some(hl) = node
        .raw_prop_clean("headline")
        .or_else(|| node.raw_prop_clean("subtitle"))
    {
        let clean_hl = strip_inline_rich_tags(&hl).trim().to_string();
        if !clean_hl.is_empty() {
            out.push(format!("{}{}", indent, clean_hl));
        }
    }
    if let Some(st) = node
        .raw_prop_clean("status")
        .or_else(|| node.raw_prop_clean("caption"))
    {
        let clean_st = strip_inline_rich_tags(&st).trim().to_string();
        if !clean_st.is_empty() {
            out.push(format!("{}{}", indent, clean_st));
        }
    }
    for p in &node.body_text {
        let clean_p = strip_inline_rich_tags(p).trim().to_string();
        if !clean_p.is_empty() {
            out.push(format!("{}{}", indent, clean_p));
        }
    }
    if let Some(notes) = node.raw_prop_clean("notes") {
        let clean_n = strip_inline_rich_tags(&notes).trim().to_string();
        if !clean_n.is_empty() {
            out.push(format!("{}{}", indent, clean_n));
        }
    }
    for child in &node.children {
        if child.kind != "slide" {
            collect_printable_plain_lines(child, depth + 1, mode, out);
        }
    }
}

pub fn build_printable_plain_text(
    title: &str,
    address: &str,
    ast: Option<&SmlNode>,
    raw_fallback: &str,
    include_header: bool,
) -> String {
    build_printable_plain_text_for_mode(
        title,
        address,
        ast,
        raw_fallback,
        include_header,
        PrintContentMode::CleanPlainText,
    )
}

pub fn build_printable_plain_text_for_mode(
    title: &str,
    address: &str,
    ast: Option<&SmlNode>,
    raw_fallback: &str,
    include_header: bool,
    mode: PrintContentMode,
) -> String {
    let mut lines = Vec::new();
    if include_header {
        lines.push(title.trim().to_string());
        lines.push(address.trim().to_string());
        lines.push(String::new());
    }
    if let Some(root) = ast {
        collect_printable_plain_lines(root, 0, mode, &mut lines);
    } else {
        let readable = extract_readable_text_from_html(raw_fallback);
        for l in readable.lines() {
            lines.push(l.to_string());
        }
    }
    lines.join("\n").trim().to_string()
}

/// Sanitizes Unicode/emoji symbols that cause macOS CUPS `texttopdf` to truncate mid-page
/// and wraps every line cleanly at word boundaries to `max_cols` columns.
pub fn sanitize_and_wrap_for_cups_lp(input: &str, max_cols: usize) -> String {
    let max_c = max_cols.max(32);
    let mut out_lines: Vec<String> = Vec::new();

    for raw_line in input.lines() {
        let mut clean = String::with_capacity(raw_line.len());
        for ch in raw_line.chars() {
            match ch {
                '\u{2022}' | '\u{25CF}' | '\u{25AA}' => clean.push('*'),
                '\u{2014}' | '\u{2013}' | '\u{2500}' => clean.push('-'),
                '\u{2550}' => clean.push('='),
                '\u{201C}' | '\u{201D}' => clean.push('"'),
                '\u{2018}' | '\u{2019}' => clean.push('\''),
                '\u{2026}' => clean.push_str("..."),
                '\u{25B6}' | '\u{25B8}' => clean.push('>'),
                '\u{2192}' => clean.push_str("->"),
                '\u{2190}' => clean.push_str("<-"),
                '\u{00A0}' => clean.push(' '),
                // Drop 4-byte SMP emojis, variation selectors, and zero-width joiners that
                // make CUPS `texttopdf` abort and truncate the rest of the printed document!
                c if (c as u32) > 0x00FF => {}
                c if c.is_control() && c != '\t' => {}
                c => clean.push(c),
            }
        }
        let trimmed_end = clean.trim_end();
        if trimmed_end.trim().is_empty() {
            out_lines.push(String::new());
            continue;
        }
        // Preserve leading indentation (capped to 8 spaces)
        let indent_len = trimmed_end
            .chars()
            .take_while(|c| *c == ' ')
            .count()
            .min(8);
        let indent = " ".repeat(indent_len);
        let content = trimmed_end[indent_len..].trim();
        let avail = max_c.saturating_sub(indent_len).max(20);

        let mut cur = String::new();
        for word in content.split_whitespace() {
            if cur.is_empty() {
                cur.push_str(word);
            } else if cur.chars().count() + 1 + word.chars().count() <= avail {
                cur.push(' ');
                cur.push_str(word);
            } else {
                out_lines.push(format!("{}{}", indent, cur));
                cur.clear();
                cur.push_str(word);
            }
        }
        if !cur.is_empty() {
            out_lines.push(format!("{}{}", indent, cur));
        }
    }

    let mut result = out_lines.join("\n");
    if !result.ends_with('\n') {
        result.push('\n');
    }
    result
}

pub fn discover_system_printers() -> (Vec<String>, Option<String>) {
    let mut printers = Vec::new();
    let mut default_printer = None;

    if let Ok(out) = std::process::Command::new("lpstat").arg("-d").output() {
        let s = String::from_utf8_lossy(&out.stdout);
        for line in s.lines() {
            if let Some((_, rhs)) = line.split_once(':') {
                let p = rhs.trim();
                if !p.is_empty() && !p.contains("no system default") {
                    default_printer = Some(p.to_string());
                }
            }
        }
    }

    if let Ok(out) = std::process::Command::new("lpstat").arg("-a").output() {
        let s = String::from_utf8_lossy(&out.stdout);
        for line in s.lines() {
            if let Some(first) = line.split_whitespace().next() {
                let clean = first.trim();
                if !clean.is_empty() && !printers.iter().any(|p| p == clean) {
                    printers.push(clean.to_string());
                }
            }
        }
    }

    if printers.is_empty() {
        if let Ok(out) = std::process::Command::new("lpstat").arg("-p").output() {
            let s = String::from_utf8_lossy(&out.stdout);
            for line in s.lines() {
                let mut parts = line.split_whitespace();
                if parts.next() == Some("printer") {
                    if let Some(name) = parts.next() {
                        if !printers.iter().any(|p| p == name) {
                            printers.push(name.to_string());
                        }
                    }
                }
            }
        }
    }

    (printers, default_printer)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PrintStudioAction {
    None,
    TriggerInAppNativePrintSheet(PathBuf),
    PrintedToast(String),
}

pub struct PrintStudioWindow {
    pub open: bool,
    pub doc_title: String,
    pub doc_address: String,
    pub cached_ast: Option<SmlNode>,
    pub cached_raw_fallback: String,
    pub printable_html_path: Option<PathBuf>,
    pub preview_text: String,
    pub printers: Vec<String>,
    pub selected_printer: String,
    pub copies: u32,
    pub landscape: bool,
    pub paper_size: String,
    pub duplex: bool,
    pub include_header: bool,
    pub content_mode: PrintContentMode,
    pub status_banner: String,
}

impl Default for PrintStudioWindow {
    fn default() -> Self {
        Self {
            open: false,
            doc_title: String::new(),
            doc_address: String::new(),
            cached_ast: None,
            cached_raw_fallback: String::new(),
            printable_html_path: None,
            preview_text: String::new(),
            printers: Vec::new(),
            selected_printer: "__in_app_native__".to_string(),
            copies: 1,
            landscape: false,
            paper_size: "A4".to_string(),
            duplex: false,
            include_header: true,
            content_mode: PrintContentMode::PageLayout,
            status_banner: String::new(),
        }
    }
}

impl PrintStudioWindow {
    pub fn rebuild_outputs(&mut self) {
        self.printable_html_path = export_printable_html_with_options(
            &self.doc_title,
            &self.doc_address,
            self.cached_ast.as_ref(),
            &self.cached_raw_fallback,
            self.include_header,
            self.content_mode,
            &self.paper_size,
            self.landscape,
        )
        .ok();
        // Preview body reflects the chosen PrintContentMode immediately!
        self.preview_text = build_printable_plain_text_for_mode(
            &self.doc_title,
            &self.doc_address,
            self.cached_ast.as_ref(),
            &self.cached_raw_fallback,
            false,
            self.content_mode,
        );
    }

    pub fn open_for_document(
        &mut self,
        title: &str,
        address: &str,
        ast: Option<&SmlNode>,
        raw_fallback: &str,
    ) {
        self.doc_title = title.to_string();
        self.doc_address = address.to_string();
        self.cached_ast = ast.cloned();
        self.cached_raw_fallback = raw_fallback.to_string();
        self.rebuild_outputs();
        self.refresh_printers();
        self.status_banner = format!(
            "🖨 Ready to print '{}' inside SpaceBrowser (no external browser needed).",
            title
        );
        self.open = true;
    }

    pub fn refresh_printers(&mut self) {
        let (list, def) = discover_system_printers();
        self.printers = list;
        if let Some(d) = def {
            if self.printers.iter().any(|p| p == &d) {
                self.selected_printer = d;
                return;
            }
        }
        if let Some(first) = self.printers.first() {
            self.selected_printer = first.clone();
        } else {
            self.selected_printer = "__in_app_native__".to_string();
        }
    }

    pub fn spool_direct_print_job(&mut self) -> Result<String, String> {
        let raw_spool = if self.include_header {
            format!(
                "{}\n{}\n----------------------------------------------------------------------\n\n{}",
                self.doc_title.trim(),
                self.doc_address.trim(),
                self.preview_text
            )
        } else {
            self.preview_text.clone()
        };
        // Word-wrap cleanly at word boundaries AND replace 4-byte SMP emojis / unsupported
        // glyph characters so macOS CUPS `texttopdf` never truncates mid-page or chops words!
        let max_cols: usize = if self.landscape { 100 } else { 70 };
        let clean_spool = sanitize_and_wrap_for_cups_lp(&raw_spool, max_cols);

        let txt_path = std::env::temp_dir().join("space_browser_print_job.txt");
        std::fs::write(&txt_path, clean_spool.as_bytes())
            .map_err(|e| format!("Could not write print spool file: {}", e))?;

        let mut cmd = std::process::Command::new("lp");
        if self.selected_printer != "__in_app_native__"
            && self.selected_printer != "__default_cups__"
            && !self.selected_printer.trim().is_empty()
        {
            cmd.arg("-d").arg(&self.selected_printer);
        }
        cmd.arg("-n").arg(self.copies.clamp(1, 50).to_string());
        cmd.arg("-t").arg(&self.doc_title);
        cmd.arg("-o").arg(format!("media={}", self.paper_size));
        // Generous 0.75" (54pt / 19mm) margins on all four sides + crisp 11-cpi / 6-lpi typography
        cmd.arg("-o").arg("page-left=54");
        cmd.arg("-o").arg("page-right=54");
        cmd.arg("-o").arg("page-top=54");
        cmd.arg("-o").arg("page-bottom=54");
        cmd.arg("-o").arg("cpi=11");
        cmd.arg("-o").arg("lpi=6");
        if self.landscape {
            cmd.arg("-o").arg("landscape");
        }
        if self.duplex {
            cmd.arg("-o").arg("sides=two-sided-long-edge");
        } else {
            cmd.arg("-o").arg("sides=one-sided");
        }
        cmd.arg(&txt_path);

        match cmd.output() {
            Ok(out) if out.status.success() => {
                let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
                let msg = if stdout.is_empty() {
                    format!(
                        "🖨 Sent '{}' ({} cop{}) to printer '{}'",
                        self.doc_title,
                        self.copies,
                        if self.copies == 1 { "y" } else { "ies" },
                        if self.selected_printer.starts_with("__") {
                            "System Default Printer"
                        } else {
                            &self.selected_printer
                        }
                    )
                } else {
                    format!("🖨 Printed '{}': {}", self.doc_title, stdout)
                };
                self.status_banner = msg.clone();
                Ok(msg)
            }
            Ok(out) => {
                let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
                Err(if stderr.is_empty() {
                    "CUPS lp command returned non-zero status".to_string()
                } else {
                    stderr
                })
            }
            Err(e) => Err(format!("Could not invoke system 'lp' spooler: {}", e)),
        }
    }

    pub fn render_window(&mut self, ctx: &egui::Context) -> PrintStudioAction {
        if !self.open {
            return PrintStudioAction::None;
        }
        let mut keep_open = self.open;
        let mut action = PrintStudioAction::None;

        egui::Window::new(crate::i18n::tr("🖨 SpaceBrowser Native Print Studio"))
            .open(&mut keep_open)
            .resizable(true)
            .default_width(940.0)
            .default_height(580.0)
            .show(ctx, |ui| {
                let total_w = ui.available_width().max(520.0);
                let total_h = ui.available_height().max(360.0);
                let left_w = (total_w * 0.40).clamp(290.0, 410.0);
                let right_w = (total_w - left_w - 14.0).max(220.0);

                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 14.0;

                    // =============================================================
                    // LEFT PANEL: DOCUMENT INFO & PRINT CONTROLS
                    // =============================================================
                    egui::Frame::none()
                        .fill(Color32::from_rgba_unmultiplied(15, 23, 42, 180))
                        .stroke(Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(148, 163, 184, 55)))
                        .rounding(Rounding::same(8.0))
                        .inner_margin(egui::Margin::same(12.0))
                        .show(ui, |ui| {
                            ui.set_width(left_w - 26.0);
                            ui.set_min_height((total_h - 28.0).max(300.0));
                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new(crate::i18n::tr("📋 Document & Print Settings"))
                                        .size(13.5)
                                        .strong()
                                        .color(Color32::from_rgb(56, 189, 248)),
                                );
                                ui.add_space(4.0);
                                ui.label(
                                    RichText::new(format!(
                                        "{} {}",
                                        crate::i18n::tr("Title:"),
                                        self.doc_title
                                    ))
                                    .strong()
                                    .color(Color32::from_rgb(240, 244, 248)),
                                );
                                ui.label(
                                    RichText::new(&self.doc_address)
                                        .size(11.0)
                                        .color(Color32::from_rgb(148, 163, 184)),
                                );
                                ui.separator();

                                ui.label(
                                    RichText::new(crate::i18n::tr("Destination Printer:")).strong(),
                                );
                                ui.horizontal(|ui| {
                                    let selected_lbl = match self.selected_printer.as_str() {
                                        "__in_app_native__" => {
                                            crate::i18n::tr("🪟 Native OS Print Sheet (In-App)")
                                        }
                                        "__default_cups__" => {
                                            crate::i18n::tr("🖨 System Default CUPS Printer")
                                        }
                                        other => format!("🖨 {}", other),
                                    };
                                    egui::ComboBox::from_id_salt("print_studio_printer_combo")
                                        .width((left_w - 110.0).max(160.0))
                                        .selected_text(selected_lbl)
                                        .show_ui(ui, |ui| {
                                            for p in &self.printers {
                                                ui.selectable_value(
                                                    &mut self.selected_printer,
                                                    p.clone(),
                                                    format!("🖨 {}", p),
                                                );
                                            }
                                            ui.selectable_value(
                                                &mut self.selected_printer,
                                                "__default_cups__".to_string(),
                                                crate::i18n::tr("🖨 System Default CUPS Printer"),
                                            );
                                            ui.selectable_value(
                                                &mut self.selected_printer,
                                                "__in_app_native__".to_string(),
                                                crate::i18n::tr("🪟 Native OS Print Sheet (In-App)"),
                                            );
                                        });
                                    if ui
                                        .small_button("🔄")
                                        .on_hover_text("Scan connected system printers via CUPS (lpstat)")
                                        .clicked()
                                    {
                                        self.refresh_printers();
                                    }
                                });

                                let mut layout_opts_changed = false;
                                ui.add_space(6.0);
                                ui.label(
                                    RichText::new(crate::i18n::tr("Copies & Paper Size:")).strong(),
                                );
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(crate::i18n::tr("Copies:"));
                                    ui.add(egui::DragValue::new(&mut self.copies).range(1..=50));
                                    ui.add_space(6.0);
                                    for ps in ["A4", "Letter", "Legal"] {
                                        if ui
                                            .selectable_label(self.paper_size == ps, ps)
                                            .clicked()
                                        {
                                            self.paper_size = ps.to_string();
                                            layout_opts_changed = true;
                                        }
                                    }
                                });

                                ui.add_space(6.0);
                                ui.label(
                                    RichText::new(crate::i18n::tr("Orientation & Options:"))
                                        .strong(),
                                );
                                ui.horizontal_wrapped(|ui| {
                                    if ui
                                        .selectable_label(
                                            !self.landscape,
                                            crate::i18n::tr("📄 Portrait"),
                                        )
                                        .clicked()
                                    {
                                        self.landscape = false;
                                        layout_opts_changed = true;
                                    }
                                    if ui
                                        .selectable_label(
                                            self.landscape,
                                            crate::i18n::tr("📆 Landscape"),
                                        )
                                        .clicked()
                                    {
                                        self.landscape = true;
                                        layout_opts_changed = true;
                                    }
                                });
                                ui.horizontal_wrapped(|ui| {
                                    ui.checkbox(
                                        &mut self.duplex,
                                        crate::i18n::tr("Two-Sided (Duplex)"),
                                    );
                                    if ui
                                        .checkbox(
                                            &mut self.include_header,
                                            crate::i18n::tr("Include Webpage Info (Title & URL)"),
                                        )
                                        .changed()
                                    {
                                        layout_opts_changed = true;
                                    }
                                });
                                ui.add_space(4.0);
                                ui.label(
                                    RichText::new(crate::i18n::tr("Print Content Mode:")).strong(),
                                );
                                ui.horizontal_wrapped(|ui| {
                                    if ui
                                        .selectable_label(
                                            self.content_mode == PrintContentMode::PageLayout,
                                            crate::i18n::tr("🎨 Page Layout"),
                                        )
                                        .on_hover_text(
                                            "Print faithful 12-column page layout with cards, banners, and pictures",
                                        )
                                        .clicked()
                                    {
                                        self.content_mode = PrintContentMode::PageLayout;
                                        layout_opts_changed = true;
                                    }
                                    if ui
                                        .selectable_label(
                                            self.content_mode == PrintContentMode::TextAndPictures,
                                            crate::i18n::tr("🖼 Text + Pictures"),
                                        )
                                        .on_hover_text(
                                            "Print clean full-width stacked reading flow with pictures",
                                        )
                                        .clicked()
                                    {
                                        self.content_mode = PrintContentMode::TextAndPictures;
                                        layout_opts_changed = true;
                                    }
                                    if ui
                                        .selectable_label(
                                            self.content_mode == PrintContentMode::CleanPlainText,
                                            crate::i18n::tr("📄 Clean Plain Text"),
                                        )
                                        .on_hover_text(
                                            "Print pure unformatted text only (no boxes, no borders, no pictures)",
                                        )
                                        .clicked()
                                    {
                                        self.content_mode = PrintContentMode::CleanPlainText;
                                        layout_opts_changed = true;
                                    }
                                });
                                if layout_opts_changed {
                                    self.rebuild_outputs();
                                }

                                ui.add_space(8.0);
                                ui.separator();
                                ui.add_space(4.0);

                                if ui
                                    .add_sized(
                                        Vec2::new(left_w - 30.0, 28.0),
                                        egui::Button::new(
                                            RichText::new(crate::i18n::tr("🖨 Print Now"))
                                                .strong()
                                                .color(Color32::from_rgb(52, 211, 153)),
                                        ),
                                    )
                                    .on_hover_text(
                                        "Print directly to the selected printer (or open the in-app OS print sheet)",
                                    )
                                    .clicked()
                                {
                                    if self.selected_printer == "__in_app_native__" {
                                        if let Some(ref p) = self.printable_html_path {
                                            self.status_banner =
                                                "🪟 Opening Native OS Print Dialog inside SpaceBrowser…"
                                                    .into();
                                            action =
                                                PrintStudioAction::TriggerInAppNativePrintSheet(
                                                    p.clone(),
                                                );
                                        }
                                    } else {
                                        match self.spool_direct_print_job() {
                                            Ok(msg) => {
                                                action = PrintStudioAction::PrintedToast(msg);
                                            }
                                            Err(err) => {
                                                if let Some(ref p) = self.printable_html_path {
                                                    self.status_banner = format!(
                                                        "ℹ Direct spooler note ({}); opening in-app OS print sheet…",
                                                        err
                                                    );
                                                    action = PrintStudioAction::TriggerInAppNativePrintSheet(
                                                        p.clone(),
                                                    );
                                                } else {
                                                    self.status_banner =
                                                        format!("✖ Print error: {}", err);
                                                }
                                            }
                                        }
                                    }
                                }

                                ui.add_space(4.0);
                                if ui
                                    .add_sized(
                                        Vec2::new(left_w - 30.0, 26.0),
                                        egui::Button::new(crate::i18n::tr(
                                            "🪟 Native OS Print Sheet (In-App)",
                                        )),
                                    )
                                    .on_hover_text(
                                        "Open macOS / OS native Print & Save-as-PDF sheet directly inside SpaceBrowser",
                                    )
                                    .clicked()
                                {
                                    if let Some(ref p) = self.printable_html_path {
                                        self.status_banner =
                                            "🪟 Triggered native OS Print Sheet inside SpaceBrowser"
                                                .into();
                                        action = PrintStudioAction::TriggerInAppNativePrintSheet(
                                            p.clone(),
                                        );
                                    }
                                }

                                ui.add_space(4.0);
                                if ui
                                    .add_sized(
                                        Vec2::new(left_w - 30.0, 26.0),
                                        egui::Button::new(crate::i18n::tr(
                                            "💾 Export Printable Sheet to ~/Downloads",
                                        )),
                                    )
                                    .clicked()
                                {
                                    if let Some(ref src_p) = self.printable_html_path {
                                        let dl_dir = std::env::var("HOME")
                                            .map(|h| PathBuf::from(h).join("Downloads"))
                                            .unwrap_or_else(|_| std::env::temp_dir());
                                        let _ = std::fs::create_dir_all(&dl_dir);
                                        let safe_stem: String = self
                                            .doc_title
                                            .chars()
                                            .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
                                            .collect();
                                        let dest = dl_dir.join(format!(
                                            "{}_printable.html",
                                            safe_stem.trim_matches('_')
                                        ));
                                        if std::fs::copy(src_p, &dest).is_ok() {
                                            let msg = format!(
                                                "💾 Saved printable sheet to {}",
                                                dest.display()
                                            );
                                            self.status_banner = msg.clone();
                                            action = PrintStudioAction::PrintedToast(msg);
                                        }
                                    }
                                }

                                if !self.status_banner.is_empty() {
                                    ui.add_space(8.0);
                                    ui.colored_label(
                                        Color32::from_rgb(125, 211, 252),
                                        &self.status_banner,
                                    );
                                }
                            });
                        });

                    // =============================================================
                    // RIGHT COLUMN: LIVE PRINTED PAGE PREVIEW (PAPER SHEET)
                    // =============================================================
                    ui.vertical(|ui| {
                        ui.set_width(right_w);
                        let orient_lbl = if self.landscape {
                            crate::i18n::tr("Landscape")
                        } else {
                            crate::i18n::tr("Portrait")
                        };
                        let duplex_lbl = if self.duplex {
                            format!(" • {}", crate::i18n::tr("Two-Sided (Duplex)"))
                        } else {
                            String::new()
                        };
                        let mode_lbl = match self.content_mode {
                            PrintContentMode::PageLayout => crate::i18n::tr("🎨 Page Layout"),
                            PrintContentMode::TextAndPictures => {
                                crate::i18n::tr("🖼 Text + Pictures")
                            }
                            PrintContentMode::CleanPlainText => {
                                crate::i18n::tr("📄 Clean Plain Text")
                            }
                        };
                        ui.label(
                            RichText::new(format!(
                                "{} — {} • {} • {} • {}×{}",
                                crate::i18n::tr("📄 Print Preview"),
                                self.paper_size,
                                orient_lbl,
                                mode_lbl,
                                self.copies,
                                duplex_lbl
                            ))
                            .size(12.5)
                            .strong()
                            .color(Color32::from_rgb(203, 213, 225)),
                        );
                        ui.add_space(4.0);

                        let base_aspect = match self.paper_size.as_str() {
                            "Letter" => 8.5_f32 / 11.0_f32,
                            "Legal" => 8.5_f32 / 14.0_f32,
                            _ => 210.0_f32 / 297.0_f32, // A4
                        };
                        let paper_aspect = if self.landscape {
                            1.0_f32 / base_aspect
                        } else {
                            base_aspect
                        };
                        let preview_area_h = (total_h - 32.0).max(280.0);
                        let paper_w = (right_w - 8.0)
                            .min(preview_area_h * paper_aspect)
                            .max(200.0);

                        egui::ScrollArea::vertical()
                            .id_salt("print_studio_right_paper_scroll")
                            .max_height(preview_area_h)
                            .show(ui, |ui| {
                                let pad_x = ((right_w - paper_w) * 0.5).max(0.0);
                                ui.horizontal_top(|ui| {
                                    if pad_x > 0.5 {
                                        ui.add_space(pad_x);
                                    }
                                    egui::Frame::none()
                                        .fill(Color32::from_rgb(252, 252, 249))
                                        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(203, 213, 225)))
                                        .rounding(Rounding::same(3.0))
                                        .shadow(egui::epaint::Shadow {
                                            offset: Vec2::new(0.0, 3.0),
                                            blur: 10.0,
                                            spread: 0.0,
                                            color: Color32::from_black_alpha(95),
                                        })
                                        .inner_margin(egui::Margin::symmetric(24.0, 22.0))
                                        .show(ui, |ui| {
                                            let sheet_inner_w = (paper_w - 50.0).max(160.0);
                                            ui.vertical(|ui| {
                                                ui.set_width(sheet_inner_w);
                                                ui.set_max_width(sheet_inner_w);
                                                ui.set_min_height((paper_w / paper_aspect - 46.0).max(220.0));
                                                if self.include_header {
                                                    ui.add(
                                                        egui::Label::new(
                                                            RichText::new(&self.doc_title)
                                                                .size(15.0)
                                                                .strong()
                                                                .color(Color32::from_rgb(15, 23, 42)),
                                                        )
                                                        .wrap(),
                                                    );
                                                    ui.add(
                                                        egui::Label::new(
                                                            RichText::new(&self.doc_address)
                                                                .size(10.5)
                                                                .color(Color32::from_rgb(71, 85, 105)),
                                                        )
                                                        .wrap(),
                                                    );
                                                    ui.add_space(4.0);
                                                    let rule_rect = ui.allocate_space(Vec2::new(sheet_inner_w, 2.0)).1;
                                                    ui.painter().line_segment(
                                                        [
                                                            egui::Pos2::new(rule_rect.left(), rule_rect.center().y),
                                                            egui::Pos2::new(rule_rect.right(), rule_rect.center().y),
                                                        ],
                                                        Stroke::new(1.0_f32, Color32::from_rgb(148, 163, 184)),
                                                    );
                                                    ui.add_space(6.0);
                                                }
                                                ui.add(
                                                    egui::TextEdit::multiline(&mut self.preview_text)
                                                        .frame(false)
                                                        .font(egui::FontId::proportional(12.0))
                                                        .text_color(Color32::from_rgb(24, 27, 32))
                                                        .desired_width(sheet_inner_w)
                                                        .desired_rows(18),
                                                );
                                            });
                                        });
                                });
                            });
                    });
                });
            });

        self.open = keep_open;
        action
    }
}

// ============================================================================
// SPELLCHECKER TOOL (BUILT-IN DICTIONARY + SML CONTENT SCANNER + SUGGESTIONS)
// ============================================================================

const CORE_ENGLISH_WORDS: &str = r#"
a about above across act action active actual add added address after again against age air all allow almost
along already also always am among amount an and animation another answer any anyone anything app apple
application apply approach april archive area around art article artist as ask at atmosphere audio author
auto autoplay available avenue away back background badge balance band banner bar base based basic be
beautiful because become bed been before began begin beginner behind being believe below best better between
beyond big binary bio bit black blend block blog blue board body bold book bookmark border both bottom box
branch brand break bridge bright bring browser build builder built button buttons by cache call called came
camera can canvas caption card cards care case cat category center centered century change changes channel
chapter character check choice choose chrome cinema circle city class clean clear click close cloud code
coding cold collection color colors colour colours column columns combine come common community compact
compare complete composer computer concept condition config connect connection console contact container
content context continue control controls convert converter copy core corner cosmic could count country
course cover create created creator crisp cross css current cursor custom cut cutout cyan dark data database
date day daylight dead deal december deep default define degree delay delete demo design designer designing
desktop detail details dev develop developer device dialog did different digital dim direct directory
discover display dissolve distance div divider do docs document domain done door down download downloadable
downloader downloads drag drawer dreamweaver drop dropdown dual during each early earth east easy edge edit
editable edited editing editor effect efficient eight either electric element elements else email embed
embedded emoji empty enable enabled end engine english enough enter entry environment equal error especially
even evening event events every everyone everything example except excite experience explain explore export
ext extend external extra eye face fact fail failed fall family far fast favorite favorites feature featured
features february feel feet few field fields figure file filename files fill filter find finder fine fire
first five fixed flat float floating floor flow focus focused folder follow font fonts footer for force form
format formatting forward four frame framed frames free fresh friend from front full fun function future
gallery game gap garden gas gate gather gave general generate georgia get gif glass global glow go gold
golden good google got grace gradient grand graphic graphics gray great green grey grid group grow guide
guild had half halo hand handle handler hands happen happy hard has have he head header heading headings
hear heart heat heavy height held hello help helvetica her here hero high highlight highlighted history hit
hold holding home horizontal host hot hour house hover how href html http https hub human hundred icon icons
id ide idea if image images img import in include index indent inline inner input inputs insert inside
inspector install instant instead intensity interactive interface internet into invalid is island issue it
italic item items its itself january java javascript join jpeg jpg july june just justify keep kept key
keyboard keys kind know known Kyoto lab label labels language large last late later launch layer layered
layers layout lead learn least leave left legacy legend length less let letter level library light lighting
like limit line linear lines link links list live load loaded loader loading local lock locked login long
look loop looping lost lot love low lower luminescence machine mac macos made main major make making manager
manifest many map margin mark markdown market master match material math matter may maybe me mean media
medium member menu menus message meta meter middle might mile million mind mine minimal minute mirror miss
 modal mode modern modify moment Monday money month moon more morning most mother motion mouse move movement
movie much music must muted my mysql name named names narrow native natural nature nav navbar navigate
navigation near neat nebula necessary need needed network never new next nice night nine no node nodes none
normal north not note nothing notice november now number numbers object obsidian october of off offset often
oh oil ok old on once one ones only open opened opening opera operation option optional options or order
org origin original other others our out outcome outer output over overflow overlay override own owner page
pages padding paint painter pair palette panel panels paper paragraph paragraphs parent part particular
pass password passwords paste path pattern pause paused peace pearl peer people per percent performance
period person personal phone photo picture pictures piece pill pills pixel pixels place placed plain plan
planet plant platform play playback player playing please plist plus png point pointer points policy poll
pool pop popup portal portals position possible post poster Postgres postgresql power practice pre prefer
prefix present preset presets press preview previous price primary print printable private probably problem
process product program prog project prompt proper properties property protect provide public pull pure push
put python quality quarter query question quick quickly quiet quite quote quotes radius rain raise ram range
raster rather ratio raw reach read reader reading ready real really reason receive recent recently recode
recoded recoder record red reduce ref reference refresh register registered registry regular relation
release reload remember remove removed render rendered renderer rendering replace replaced reply report
request require reset resize resolution resource response rest restore result results return reveal reverse
right ring rise river road rock role rollover room root rose rotate rotating round rounded rounding row rows
ruby rule rules run running rust safe said same sample sand save saved saving scale scaled scaling scan
scene schedule school science screen script scroll scrollbar scrolling sea search searchable second seconds
section sections see seed seem seen select selectable selected selection self semantic send sense sent
sentence separate separator september sequence serif server service session set sets setting settings seven
several shadow shape share shared sheet shell shimmer shine ship short shortcut shortcuts should show
showcase shown side sight sign signature silent silver similar simple simply since single site sites six
size sized sizes sky slate sleep slide slider slow small smooth snap snow so social soft software solid
some someone something sometimes song soon sort sound soundscape source space spacebrowser spaceide spacelist
spacemint spacepages spacer spaces span spark sparkle sparkles spatial speak special specific spell
spellcheck spellchecker spend spin spinner split spot spread spring sql sqlite square stage stamp standard
star stardust starfield starlight start started starter state static station status stay step steps stem
sticker still stock stone stop stopped storage store stored story straight strange stream street stretch
strict strike string strip stroke strong structure studio study style styled styles styling sub subject
submit submitted subtitle subtle succeed success such sudden suffix suggest suggested suggestion suggestions
suite summary summer sun super support supported surface svg switch symbol symbols system tab table tables
tag tags take taken talk tall target task team tech tell temp template templates ten term test text textarea
textedit texture textures than thank that the their them theme themes themselves then there these they thing
things think third this those though thought thousand three through throughout throw thus tight time times
tint tiny tip title titles to toast today together toggle token tone too tool toolbar tools top total touch
toward town track tracking tracks trade traditional traffic train transparent travel tree triangle trip true
trunk trust try tsv Tuesday turn turned twelve twenty two type types typography ui ultra under underline
undo unicode unit universe unless until up update updated updates upload uploaded uri url urls us usage use
used useful user users using usual utf valley value values variant various vector version verse vertical
very video videos view viewport views vintage violet visit visitor visual visuals voice volume wait walk
wall want warm warning was watch water wave wav way we web webpage webpages webring website websites
Wednesday week weight welcome well went were west what whatever wheel when where whether which while white
who whole whom whose why wide widget widgets width wild will win window windows wing winter wire with within
without word words work worker working works workspace world would write writer writing written wrong wrote
xml year years yellow yes yet you young your yourself zen zero zoom zoomed
"#;

#[derive(Debug, Clone)]
pub struct MisspelledWord {
    pub word: String,
    pub suggestions: Vec<String>,
}

pub struct SpellcheckerState {
    pub open: bool,
    pub enabled_highlight: bool,
    dictionary: HashSet<String>,
    custom_words: HashSet<String>,
    pub findings: Vec<MisspelledWord>,
    pub status_msg: String,
    pub custom_word_input: String,
}

impl Default for SpellcheckerState {
    fn default() -> Self {
        let mut dictionary = HashSet::with_capacity(2048);
        for w in CORE_ENGLISH_WORDS.split_whitespace() {
            let clean = w.trim().to_ascii_lowercase();
            if !clean.is_empty() {
                dictionary.insert(clean);
            }
        }
        let custom_words = Self::load_custom_words_from_disk();
        Self {
            open: false,
            enabled_highlight: true,
            dictionary,
            custom_words,
            findings: Vec::new(),
            status_msg: "Click 'Scan Page Text' to check spelling across your page.".to_string(),
            custom_word_input: String::new(),
        }
    }
}

impl SpellcheckerState {
    fn custom_dict_path() -> Option<PathBuf> {
        std::env::var_os("HOME")
            .or_else(|| std::env::var_os("USERPROFILE"))
            .map(|h| PathBuf::from(h).join(".space_browser").join("custom_dictionary.txt"))
    }

    fn load_custom_words_from_disk() -> HashSet<String> {
        let mut set = HashSet::new();
        if let Some(p) = Self::custom_dict_path() {
            if let Ok(raw) = std::fs::read_to_string(p) {
                for line in raw.lines() {
                    let w = line.trim().to_ascii_lowercase();
                    if !w.is_empty() {
                        set.insert(w);
                    }
                }
            }
        }
        set
    }

    fn persist_custom_words(&self) {
        if let Some(p) = Self::custom_dict_path() {
            if let Some(parent) = p.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let mut sorted: Vec<_> = self.custom_words.iter().cloned().collect();
            sorted.sort();
            let _ = std::fs::write(p, sorted.join("\n"));
        }
    }

    pub fn add_custom_word(&mut self, word: &str) {
        let clean = word.trim().trim_matches(|c: char| !c.is_alphabetic()).to_ascii_lowercase();
        if !clean.is_empty() {
            self.custom_words.insert(clean);
            self.persist_custom_words();
        }
    }

    pub fn is_word_valid(&self, raw_word: &str) -> bool {
        let trimmed = raw_word.trim_matches(|c: char| !c.is_alphabetic());
        if trimmed.len() <= 2 {
            return true;
        }
        // Skip acronyms (e.g. SML, GPU, HTTP, CSS, PNG) or words with digits/paths
        if raw_word.chars().any(|c| c.is_ascii_digit() || c == '_' || c == '/' || c == ':' || c == '@' || c == '#') {
            return true;
        }
        if trimmed.chars().all(|c| c.is_uppercase()) {
            return true;
        }
        let lower = trimmed.to_ascii_lowercase();
        let lower = lower
            .strip_suffix("'s")
            .or_else(|| lower.strip_suffix("’s"))
            .unwrap_or(&lower);
        if self.dictionary.contains(lower) || self.custom_words.contains(lower) {
            return true;
        }
        // Common regular English inflections
        for suf in ["s", "es", "ed", "d", "ing", "ly", "er", "est", "ness", "ment"] {
            if let Some(stem) = lower.strip_suffix(suf) {
                if stem.len() >= 3 && (self.dictionary.contains(stem) || self.custom_words.contains(stem)) {
                    return true;
                }
                let stem_e = format!("{}e", stem);
                if stem.len() >= 3 && (self.dictionary.contains(&stem_e) || self.custom_words.contains(&stem_e)) {
                    return true;
                }
            }
        }
        if let Some(ies) = lower.strip_suffix("ies") {
            let y_form = format!("{}y", ies);
            if self.dictionary.contains(&y_form) || self.custom_words.contains(&y_form) {
                return true;
            }
        }
        false
    }

    fn suggest_for(&self, lower_word: &str) -> Vec<String> {
        let mut scored: Vec<(usize, String)> = Vec::new();
        let wlen = lower_word.chars().count();
        let first_ch = lower_word.chars().next().unwrap_or('a');
        for cand in self.dictionary.iter().chain(self.custom_words.iter()) {
            let clen = cand.chars().count();
            if clen.abs_diff(wlen) > 2 {
                continue;
            }
            let d = levenshtein_bounded(lower_word, cand, 2);
            if d <= 2 {
                let same_first = usize::from(cand.chars().next() != Some(first_ch));
                scored.push((d * 10 + same_first * 3 + clen.abs_diff(wlen), cand.clone()));
            }
        }
        scored.sort();
        scored.into_iter().take(4).map(|(_, w)| w).collect()
    }

    /// Scans quoted human text inside SML documents (or plain text) and populates `self.findings`.
    pub fn scan_sml_or_text(&mut self, sml_or_text: &str) {
        let mut seen = HashSet::new();
        let mut results = Vec::new();

        // Extract quoted string literals if this looks like SML, otherwise scan whole text
        let mut chunks: Vec<&str> = Vec::new();
        if sml_or_text.contains('{') && sml_or_text.contains('"') {
            let mut in_q = false;
            let mut q_start = 0usize;
            for (idx, ch) in sml_or_text.char_indices() {
                if ch == '"' {
                    if in_q {
                        let seg = &sml_or_text[q_start..idx];
                        if !seg.contains("://")
                            && !seg.starts_with('#')
                            && !seg.starts_with("media/")
                            && !seg.ends_with(".space")
                            && !seg.ends_with(".png")
                            && !seg.ends_with(".jpg")
                            && !seg.ends_with(".jpeg")
                            && !seg.ends_with(".gif")
                            && !seg.ends_with(".mp4")
                            && !seg.ends_with(".wav")
                            && !seg.contains('=')
                        {
                            chunks.push(seg);
                        }
                        in_q = false;
                    } else {
                        in_q = true;
                        q_start = idx + 1;
                    }
                }
            }
        } else {
            chunks.push(sml_or_text);
        }

        for chunk in chunks {
            for raw_tok in chunk.split(|c: char| c.is_whitespace() || matches!(c, '—' | '–' | '/' | ',' | ';' | '(' | ')' | '[' | ']' | '!' | '?' | ':' | '.')) {
                let clean = raw_tok.trim_matches(|c: char| !c.is_alphabetic());
                if clean.len() < 3 {
                    continue;
                }
                if !self.is_word_valid(raw_tok) {
                    let key = clean.to_ascii_lowercase();
                    if seen.insert(key.clone()) {
                        let sugs = self.suggest_for(&key);
                        results.push(MisspelledWord {
                            word: clean.to_string(),
                            suggestions: sugs,
                        });
                    }
                }
            }
        }

        self.findings = results;
        self.status_msg = if self.findings.is_empty() {
            "✔ No spelling issues found in page text!".to_string()
        } else {
            format!("Found {} potential spelling item(s).", self.findings.len())
        };
    }

    /// Renders the floating Spellchecker window. Returns `true` if `target_sml` was modified (e.g. Replace clicked).
    pub fn render_window(&mut self, ctx: &egui::Context, target_sml: &mut String) -> bool {
        if !self.open {
            return false;
        }
        let mut keep_open = self.open;
        let mut modified = false;
        let mut rescan_needed = false;

        egui::Window::new("✓ Spellchecker — SpaceBrowser & SpaceIDE")
            .open(&mut keep_open)
            .resizable(true)
            .default_width(460.0)
            .default_height(380.0)
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if ui.button("🔍 Scan Page Text").clicked() {
                        rescan_needed = true;
                    }
                    ui.checkbox(&mut self.enabled_highlight, "Enable Spellcheck");
                });
                ui.label(
                    RichText::new(&self.status_msg)
                        .size(12.0)
                        .color(Color32::from_rgb(125, 211, 252)),
                );
                ui.separator();

                let snapshot = self.findings.clone();
                if snapshot.is_empty() {
                    ui.label("All scanned words match the SpaceBrowser dictionary.");
                } else {
                    egui::ScrollArea::vertical()
                        .max_height(220.0)
                        .show(ui, |ui| {
                            for item in snapshot {
                                ui.group(|ui| {
                                    ui.horizontal_wrapped(|ui| {
                                        ui.label(
                                            RichText::new(&item.word)
                                                .color(Color32::from_rgb(251, 113, 133))
                                                .strong(),
                                        );
                                        if ui.small_button("➕ Add to Dictionary").clicked() {
                                            self.add_custom_word(&item.word);
                                            rescan_needed = true;
                                        }
                                    });
                                    if item.suggestions.is_empty() {
                                        ui.small("No close suggestions.");
                                    } else {
                                        ui.horizontal_wrapped(|ui| {
                                            ui.small("Replace with:");
                                            for sug in &item.suggestions {
                                                let replacement = preserve_initial_case(&item.word, sug);
                                                if ui.small_button(&replacement).clicked() {
                                                    *target_sml =
                                                        target_sml.replace(&item.word, &replacement);
                                                    modified = true;
                                                    rescan_needed = true;
                                                }
                                            }
                                        });
                                    }
                                });
                            }
                        });
                }

                ui.separator();
                ui.horizontal(|ui| {
                    ui.label("Custom word:");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.custom_word_input)
                            .hint_text("Add brand or name…")
                            .desired_width(170.0),
                    );
                    if ui.button("➕ Add").clicked() && !self.custom_word_input.trim().is_empty() {
                        let w = self.custom_word_input.trim().to_string();
                        self.add_custom_word(&w);
                        self.custom_word_input.clear();
                        rescan_needed = true;
                    }
                });
            });

        if rescan_needed {
            self.scan_sml_or_text(target_sml);
        }
        self.open = keep_open;
        modified
    }
}

fn preserve_initial_case(orig: &str, suggestion_lower: &str) -> String {
    if orig.chars().next().map(|c| c.is_uppercase()).unwrap_or(false) {
        let mut chs = suggestion_lower.chars();
        if let Some(first) = chs.next() {
            return format!("{}{}", first.to_uppercase(), chs.as_str());
        }
    }
    suggestion_lower.to_string()
}

fn levenshtein_bounded(a: &str, b: &str, max_d: usize) -> usize {
    let ac: Vec<char> = a.chars().collect();
    let bc: Vec<char> = b.chars().collect();
    if ac.len().abs_diff(bc.len()) > max_d {
        return max_d + 1;
    }
    let mut prev: Vec<usize> = (0..=bc.len()).collect();
    let mut curr = vec![0usize; bc.len() + 1];
    for (i, &ca) in ac.iter().enumerate() {
        curr[0] = i + 1;
        let mut row_min = curr[0];
        for (j, &cb) in bc.iter().enumerate() {
            let cost = usize::from(ca != cb);
            curr[j + 1] = (prev[j + 1] + 1)
                .min(curr[j] + 1)
                .min(prev[j] + cost);
            row_min = row_min.min(curr[j + 1]);
        }
        if row_min > max_d {
            return max_d + 1;
        }
        std::mem::swap(&mut prev, &mut curr);
    }
    prev[bc.len()]
}

// ============================================================================
// EMOJI & SYMBOLS PALETTE WINDOW
// ============================================================================

pub struct EmojiPaletteState {
    pub open: bool,
    pub active_category: usize,
    pub last_picked: String,
}

impl Default for EmojiPaletteState {
    fn default() -> Self {
        Self {
            open: false,
            active_category: 0,
            last_picked: String::new(),
        }
    }
}

const EMOJI_CATEGORIES: &[(&str, &[(&str, &str)])] = &[
    (
        "🌌 Space & Nature",
        &[
            ("🌌", "Milky Way"),
            ("✨", "Sparkles"),
            ("🚀", "Rocket"),
            ("🪐", "Ringed Planet"),
            ("🌟", "Glowing Star"),
            ("🌙", "Crescent Moon"),
            ("☀", "Sun"),
            ("☄", "Comet"),
            ("🌍", "Earth"),
            ("🌊", "Ocean Wave"),
            ("🌸", "Cherry Blossom"),
            ("🌿", "Herb / Zen Leaf"),
            ("🎋", "Bamboo"),
            ("🦋", "Butterfly"),
            ("🔥", "Fire"),
            ("❄", "Snowflake"),
        ],
    ),
    (
        "🎨 Design & Media",
        &[
            ("🎨", "Artist Palette"),
            ("🖼", "Framed Picture"),
            ("🎬", "Cinema / Video"),
            ("📷", "Camera"),
            ("🎞", "Film / GIF"),
            ("🎧", "Headphones"),
            ("🎵", "Musical Note"),
            ("🎻", "Violin"),
            ("🎹", "Keyboard"),
            ("🖌", "Paintbrush"),
            ("💎", "Gem"),
            ("📐", "Triangular Ruler"),
            ("⊞", "Grid / IDE"),
            ("🌐", "Globe / Web"),
            ("📒", "SpacePages"),
            ("💾", "Save"),
        ],
    ),
    (
        "😀 Faces & Hands",
        &[
            ("😀", "Grinning"),
            ("😊", "Smiling"),
            ("😎", "Sunglasses"),
            ("🤩", "Star-Struck"),
            ("🥳", "Party"),
            ("🤔", "Thinking"),
            ("👍", "Thumbs Up"),
            ("👏", "Clapping"),
            ("🙌", "Raising Hands"),
            ("👋", "Wave"),
            ("❤️", "Red Heart"),
            ("💜", "Purple Heart"),
            ("🩵", "Light Blue Heart"),
            ("🎉", "Tada"),
            ("🏆", "Trophy"),
            ("⚡", "Lightning"),
        ],
    ),
    (
        "→ UI & Arrows",
        &[
            ("←", "Left Arrow"),
            ("→", "Right Arrow"),
            ("↑", "Up Arrow"),
            ("↓", "Down Arrow"),
            ("↗", "North-East Arrow"),
            ("⇄", "Convert / Swap"),
            ("⟳", "Reload"),
            ("★", "Filled Star"),
            ("☆", "Outline Star"),
            ("✔", "Check Mark"),
            ("✖", "Cross"),
            ("•", "Bullet"),
            ("◆", "Diamond"),
            ("▸", "Small Triangle"),
            ("⚓", "Anchor"),
            ("🔍", "Search"),
        ],
    ),
    (
        "§ Symbols & Math",
        &[
            ("—", "Em Dash"),
            ("–", "En Dash"),
            ("©", "Copyright"),
            ("®", "Registered"),
            ("™", "Trademark"),
            ("°", "Degree"),
            ("±", "Plus-Minus"),
            ("×", "Multiply"),
            ("÷", "Divide"),
            ("∞", "Infinity"),
            ("≈", "Approximately"),
            ("£", "Pound"),
            ("$", "Dollar"),
            ("€", "Euro"),
            ("¥", "Yen"),
            ("§", "Section"),
        ],
    ),
];

impl EmojiPaletteState {
    /// Renders the floating Emoji & Symbols picker. Clicking any item copies it to the clipboard
    /// AND returns `Some(symbol)` so the caller can insert it directly into active text/code!
    pub fn render_window(&mut self, ctx: &egui::Context) -> Option<String> {
        if !self.open {
            return None;
        }
        let mut keep_open = self.open;
        let mut chosen: Option<String> = None;

        egui::Window::new("😀 Emoji & Symbols")
            .open(&mut keep_open)
            .resizable(true)
            .default_width(430.0)
            .default_height(320.0)
            .show(ctx, |ui| {
                ui.label(
                    RichText::new("Click any emoji or symbol to copy & insert into the active editor or address/find field:")
                        .size(11.5)
                        .color(Color32::from_rgb(148, 163, 184)),
                );
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    for (idx, (cat_name, _)) in EMOJI_CATEGORIES.iter().enumerate() {
                        if ui
                            .selectable_label(self.active_category == idx, *cat_name)
                            .clicked()
                        {
                            self.active_category = idx;
                        }
                    }
                });
                ui.separator();

                let (_, items) = EMOJI_CATEGORIES[self.active_category.min(EMOJI_CATEGORIES.len() - 1)];
                egui::ScrollArea::vertical().max_height(200.0).show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                        for (sym, desc) in items {
                            let resp = ui
                                .add_sized(
                                    [42.0, 36.0],
                                    egui::Button::new(RichText::new(*sym).size(20.0)),
                                )
                                .on_hover_text(format!("{} ({})", desc, sym));
                            if resp.clicked() {
                                write_clipboard_text(ctx, sym);
                                self.last_picked = (*sym).to_string();
                                chosen = Some((*sym).to_string());
                            }
                        }
                    });
                });

                if !self.last_picked.is_empty() {
                    ui.separator();
                    ui.label(
                        RichText::new(format!(
                            "✔ Copied '{}' to clipboard (ready to Paste anywhere!)",
                            self.last_picked
                        ))
                        .size(11.5)
                        .color(Color32::from_rgb(56, 189, 248)),
                    );
                }
            });

        self.open = keep_open;
        chosen
    }
}

// ============================================================================
// BROWSING HISTORY WINDOW
// ============================================================================

#[derive(Default)]
pub struct HistoryWindowState {
    pub open: bool,
    pub filter: String,
}

impl HistoryWindowState {
    pub fn render_window(
        &mut self,
        ctx: &egui::Context,
        history: &[String],
        history_pos: usize,
    ) -> Option<HistoryWindowAction> {
        if !self.open {
            return None;
        }
        let mut keep_open = self.open;
        let mut out_action = None;

        egui::Window::new("🕘 Browsing History")
            .open(&mut keep_open)
            .resizable(true)
            .default_width(480.0)
            .default_height(360.0)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Filter:");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.filter)
                            .hint_text("Search visited spaces & URLs…")
                            .desired_width(240.0),
                    );
                    if ui.button("🗑 Clear History").clicked() {
                        out_action = Some(HistoryWindowAction::ClearHistory);
                    }
                });
                ui.separator();

                let q = self.filter.trim().to_ascii_lowercase();
                egui::ScrollArea::vertical().max_height(270.0).show(ui, |ui| {
                    for (idx, entry) in history.iter().enumerate().rev() {
                        if !q.is_empty() && !entry.to_ascii_lowercase().contains(&q) {
                            continue;
                        }
                        let is_cur = idx == history_pos;
                        let prefix = if is_cur { "▶ " } else { "   " };
                        let resp = ui.selectable_label(
                            is_cur,
                            format!("{}{}. {}", prefix, idx + 1, entry),
                        );
                        if resp.clicked() {
                            out_action = Some(HistoryWindowAction::JumpToIndex(idx));
                        }
                    }
                });
            });

        self.open = keep_open;
        out_action
    }
}

pub enum HistoryWindowAction {
    JumpToIndex(usize),
    ClearHistory,
}

// ============================================================================
// SHARED HELP & VISUAL DESIGN GUIDE WINDOW (SPACEBROWSER + SPACEIDE)
// ============================================================================

pub struct HelpGuideState {
    pub open: bool,
    pub active_tab: usize,
}

impl Default for HelpGuideState {
    fn default() -> Self {
        Self {
            open: false,
            active_tab: 0,
        }
    }
}

impl HelpGuideState {
    pub fn render_window(&mut self, ctx: &egui::Context) {
        if !self.open {
            return;
        }
        let mut keep_open = self.open;
        egui::Window::new("❓ SpaceBrowser & SpaceIDE — Help & Visual Design Guide")
            .open(&mut keep_open)
            .resizable(true)
            .default_width(640.0)
            .default_height(500.0)
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for (idx, tab_lbl) in [
                        "🌐 SpaceBrowser",
                        "🛠 Editing & Right-Click",
                        "⊞ SpaceIDE Editor",
                        "🎨 Zen Picture Design",
                        "📐 SML Quick Ref",
                    ]
                    .iter()
                    .enumerate()
                    {
                        if ui.selectable_label(self.active_tab == idx, *tab_lbl).clicked() {
                            self.active_tab = idx;
                        }
                    }
                });
                ui.separator();

                egui::ScrollArea::vertical().max_height(410.0).show(ui, |ui| {
                    match self.active_tab {
                        0 => {
                            ui.heading("🌐 Navigating & Converting Pages in SpaceBrowser");
                            ui.add_space(6.0);
                            ui.label("• Native .space / .sml Pages: Rendered directly on the GPU with zero HTML/JS bloat.");
                            ui.label("• Standard HTML Websites: Displayed in an embedded WebView inside the CentralPanel. Opening any menu automatically pauses the WebView so menus are never covered.");
                            ui.label("• Convert Any HTML Page to .space: While viewing an HTML page, click '⊞ IDE' or open '🛠 Editing Tools → ⇄ Convert HTML Page in SpaceIDE' (or '</> Studio') to convert the active HTML webpage into clean SML!");
                            ui.label("• Bookmarking HTML & .space Pages: Click '☆' on the top bar or '☰ Menu → Quick Favorites → Bookmark Current Page' — HTML pages automatically use their real <title>.");
                            ui.label("• % Zoom Scale: Use '−', '100%', '+' on Row 2 to smoothly scale webpage text, pictures, banners, and cards (70%–160%) without distorting the browser toolbar.");
                            ui.label("• Smart Picture Cache: Cached pictures are automatically downscaled to efficient web resolution by default (unless Full Resolution is toggled in SpaceIDE) and rarely-used cache files are pruned automatically while keeping frequent images.");
                        }
                        1 => {
                            ui.heading("🛠 Editing Tools Menu & Right-Click Context Menu");
                            ui.add_space(6.0);
                            ui.label("• 🛠 Editing Tools (Row 1 Dropdown): Houses '🔤 Font: @theme' (all 10 standard fonts), '🖨 Print…', '☑ Select All', '✓ Spellchecker…', '😀 Emoji & Symbols…', '🔍 Find…', '🕘 History', and '❓ Help…'.");
                            ui.label("• Highlight & Right-Click Mouse Menu: Drag across webpage text, inputs, or code and right-click for Copy, Cut, Paste, Select All, Print, Save As, Back, Forward, and Reload.");
                            ui.label("• Keyboard Shortcuts: ⌘L focuses the URL pill box • ⌘F toggles Find in Page • Enter in URL bar navigates immediately.");
                        }
                        2 => {
                            ui.heading("⊞ SpaceIDE Visual Canvas & Live SML Code");
                            ui.add_space(6.0);
                            ui.label("• Hold Middle (lock_middle) Mouse Editing: When an element has 'Hold Middle' enabled, drag its Left or Right cyan/gold edge handles directly with the mouse to resize its pixel width (Max W), or drag its top grip bar to adjust vertical/horizontal pixel offset!");
                            ui.label("• 🖼 Full Resolution Picture Button: Select any picture, banner, or rollover button in SpaceIDE and click '🖼 Full Resolution' in the Inspector or toolbar to preserve ultra-sharp up to 4K resolution (`full_resolution: true`).");
                            ui.label("• </> Live SML Source Drag-Scroll: Left-click and drag downward past the bottom of the code editor to smoothly auto-scroll through long `.space` files.");
                            ui.label("• Flush Right Scrollbars: Both the Visual Canvas and Live SML Source panels place their scrollbars right on the outer edge for effortless scrolling.");
                        }
                        3 => {
                            ui.heading("🎨 CSS Zen Garden-Style Pictorial Web Design");
                            ui.add_space(6.0);
                            ui.label("Click '🎨 Zen Pictures' in SpaceIDE's top bar to open the visual picture studio and beginner templates!");
                            ui.label("• Layered Graphic Banners (`banner`): Combine a rich JPEG/PNG photo backdrop (`src`) with an optional transparent PNG title/lace overlay (`overlay_src`) and crisp typography.");
                            ui.label("• Transparent PNG Stickers (`sticker`): Place alpha-channel PNG cutouts cleanly over your page background with zero card frame.");
                            ui.label("• Animated GIFs (`gif` or `image` with `.gif`): Multi-frame `.gif` animations play and loop automatically!");
                            ui.label("• Pictorial Rollover Buttons (`rollover_button`): Specify `src` (normal image), `hover_src` (mouse-over image), and optional `active_src` (pressed image) + `href` or `set` action!");
                            ui.label("• Inline Video (`video`): Embed atmospheric `.mp4` loops (`autoplay: true, loop: true, muted: true`) right inside your visual layout.");
                        }
                        _ => {
                            ui.heading("📐 Pictorial SML Quick Snippets");
                            ui.add_space(6.0);
                            let snippet = r##"banner "Zen Horizon" (src: "media/Spatial_design_drawing_equipment_06705311_2K.jpg", overlay_src: "media/logo_alpha.png", height: 260px, full_resolution: true) {
    "Where Visual Art Meets Clean Spatial Markup"
}

row (gap: 16px, align: center) {
    rollover_button "Enter Gallery" (src: "media/nebula.jpeg", hover_src: "media/nebula2.jpeg", href: "#gallery", width: 220px, height: 68px, radius: 12px)
    sticker "PNG Cutout" (src: "media/emblem.png", width: 120px)
}

video "Inline Motion" (src: "media/galaxy_rotating_1080p.mp4", autoplay: true, loop: true, muted: true, height: 320px)"##;
                            ui.code(snippet);
                            if ui.button("📋 Copy Snippet to Clipboard").clicked() {
                                write_clipboard_text(ctx, snippet);
                            }
                        }
                    }
                });
            });
        self.open = keep_open;
    }
}
