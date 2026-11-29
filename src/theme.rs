use crate::css::{parse_css_color, parse_css_px};
use crate::fonts::normalize_font_name;
use crate::parser::SmlNode;
use eframe::egui::{self, Color32, Pos2, Rect, TextureHandle, Vec2};
use std::collections::HashMap;

#[derive(Clone)]
pub struct SpaceTheme {
    pub is_dark: bool,
    pub background: Color32,
    pub bg_image: Option<String>,
    pub bg_mode: String,
    pub page_margin: Option<f32>,
    pub surface: Color32,
    pub accent: Color32,
    pub link_color: Color32,
    pub border: Color32,
    pub text_primary: Color32,
    pub text_muted: Color32,
    pub font_heading: String,
    pub font_body: String,
    pub font_mono: String,
    pub font_display: String,
    pub font_size: f32,
    pub heading_size: f32,
    pub subheading_size: f32,
}

impl Default for SpaceTheme {
    fn default() -> Self {
        Self {
            is_dark: true,
            background: Color32::from_rgb(9, 11, 16),
            bg_image: None,
            bg_mode: "cover".to_string(),
            page_margin: None,
            surface: Color32::from_rgba_unmultiplied(18, 22, 32, 215),
            accent: Color32::from_rgb(212, 175, 55),
            link_color: Color32::from_rgb(212, 175, 55),
            border: Color32::from_rgba_unmultiplied(212, 175, 55, 70),
            text_primary: Color32::from_rgb(240, 244, 248),
            text_muted: Color32::from_rgb(148, 163, 184),
            font_heading: "helvetica".to_string(),
            font_body: "system-ui".to_string(),
            font_mono: "consolas".to_string(),
            font_display: "impact".to_string(),
            font_size: 14.0_f32,
            heading_size: 24.0_f32,
            subheading_size: 16.0_f32,
        }
    }
}

fn parse_px_size(raw: &str) -> Option<f32> {
    parse_css_px(raw, 16.0_f32, 1060.0_f32)
}

pub fn parse_sml_color(raw: &str, fallback: Color32) -> Color32 {
    parse_css_color(raw).unwrap_or(fallback)
}

impl SpaceTheme {
    pub fn from_ast(root: &SmlNode) -> Self {
        let mut theme = Self::default();
        if let Some(t_node) = root.children.iter().find(|c| c.kind == "@theme") {
            if let Some(mode) = t_node.attr_or_prop("mode") {
                if mode.trim().trim_matches('"').eq_ignore_ascii_case("light") {
                    theme.is_dark = false;
                    theme.background = Color32::from_rgb(240, 242, 245);
                    theme.surface = Color32::from_rgb(255, 255, 255);
                    theme.accent = Color32::from_rgb(74, 66, 48);
                    theme.link_color = theme.accent;
                    theme.border = Color32::from_rgba_unmultiplied(25, 25, 25, 28);
                    theme.text_primary = Color32::from_rgb(24, 27, 32);
                    theme.text_muted = Color32::from_rgb(87, 96, 106);
                }
            }
            if let Some(bg) = t_node.attr_or_prop("background") {
                theme.background = parse_sml_color(bg, theme.background);
            }
            if let Some(bg_img) = t_node
                .clean_prop("bg_image")
                .or_else(|| t_node.clean_prop("background_image"))
                .or_else(|| t_node.clean_prop("wallpaper"))
            {
                if !bg_img.trim().is_empty() {
                    theme.bg_image = Some(bg_img);
                }
            }
            if let Some(mode_raw) = t_node
                .raw_prop_clean("bg_mode")
                .or_else(|| t_node.raw_prop_clean("bg_repeat"))
            {
                let m = mode_raw.trim().to_ascii_lowercase();
                if matches!(
                    m.as_str(),
                    "repeat-x"
                        | "repeat_x"
                        | "tile-x"
                        | "repeat-x-bottom"
                        | "repeat-y"
                        | "repeat_y"
                        | "tile-y"
                        | "repeat-y-center"
                        | "repeat-y-right"
                        | "repeat"
                        | "tile"
                        | "tiled"
                        | "true"
                        | "stretch"
                        | "fill"
                        | "no-repeat"
                        | "top-left"
                        | "top-center"
                        | "top"
                        | "top-right"
                        | "bottom-left"
                        | "bottom-center"
                        | "bottom"
                        | "bottom-right"
                        | "center"
                        | "center-center"
                ) {
                    theme.bg_mode = m;
                } else {
                    theme.bg_mode = "cover".to_string();
                }
            }
            if let Some(pm) = t_node
                .raw_prop_clean("page_margin")
                .or_else(|| root.raw_prop_clean("page_margin"))
            {
                if let Some(v) = parse_px_size(&pm) {
                    theme.page_margin = Some(v.clamp(0.0_f32, 96.0_f32));
                }
            }
            if let Some(surf) = t_node.attr_or_prop("surface") {
                theme.surface = parse_sml_color(surf, theme.surface);
            }
            if let Some(acc) = t_node.attr_or_prop("accent") {
                theme.accent = parse_sml_color(acc, theme.accent);
                theme.link_color = theme.accent;
            }
            if let Some(lc) = t_node.attr_or_prop("link_color") {
                theme.link_color = parse_sml_color(lc, theme.link_color);
            }
            if let Some(bdr) = t_node.attr_or_prop("border") {
                theme.border = parse_sml_color(bdr, theme.border);
            }
            if let Some(tp) = t_node
                .attr_or_prop("text_primary")
                .or_else(|| t_node.attr_or_prop("color"))
            {
                theme.text_primary = parse_sml_color(tp, theme.text_primary);
            }
            if let Some(tm) = t_node.attr_or_prop("text_muted") {
                theme.text_muted = parse_sml_color(tm, theme.text_muted);
            }
            if let Some(f_all) = t_node.attr_or_prop("font") {
                let norm = normalize_font_name(f_all).to_string();
                theme.font_body = norm.clone();
                theme.font_heading = norm;
            }
            if let Some(fh) = t_node.attr_or_prop("font_heading") {
                theme.font_heading = normalize_font_name(fh).to_string();
            }
            if let Some(fb) = t_node.attr_or_prop("font_body") {
                theme.font_body = normalize_font_name(fb).to_string();
            }
            if let Some(fm) = t_node.attr_or_prop("font_mono") {
                theme.font_mono = normalize_font_name(fm).to_string();
            }
            if let Some(fd) = t_node.attr_or_prop("font_display") {
                theme.font_display = normalize_font_name(fd).to_string();
            }
            if let Some(fs) = t_node.attr_or_prop("font_size") {
                if let Some(v) = parse_px_size(fs) {
                    theme.font_size = v.clamp(9.0_f32, 48.0_f32);
                }
            }
            if let Some(hs) = t_node.attr_or_prop("heading_size") {
                if let Some(v) = parse_px_size(hs) {
                    theme.heading_size = v.clamp(12.0_f32, 72.0_f32);
                }
            }
            if let Some(ss) = t_node.attr_or_prop("subheading_size") {
                if let Some(v) = parse_px_size(ss) {
                    theme.subheading_size = v.clamp(10.0_f32, 56.0_f32);
                }
            }
        }
        if theme.bg_image.is_none() {
            if let Some(bg_img) = root
                .clean_prop("bg_image")
                .or_else(|| root.clean_prop("background_image"))
                .or_else(|| root.clean_prop("wallpaper"))
            {
                if !bg_img.trim().is_empty() {
                    theme.bg_image = Some(bg_img);
                }
            }
        }
        if theme.page_margin.is_none() {
            if let Some(pm) = root.raw_prop_clean("page_margin") {
                if let Some(v) = parse_px_size(&pm) {
                    theme.page_margin = Some(v.clamp(0.0_f32, 96.0_f32));
                }
            }
        }
        theme
    }
}

/// Paints a picture wallpaper inside `rect` using either `"cover"` (full aspect-preserving fill),
/// `"stretch"` (exact fill), or `"repeat"` / `"repeat-x"` / `"repeat-y"` (tiling the texture at its natural size).
pub fn build_wallpaper_shapes(
    rect: Rect,
    tex: &TextureHandle,
    mode: &str,
    alpha: u8,
) -> Vec<egui::Shape> {
    build_wallpaper_shapes_clipped(rect, rect, tex, mode, alpha)
}

/// Viewport-clipped variant of [`build_wallpaper_shapes`]: skips offscreen panels completely
/// and only emits tiled quads intersecting `clip_rect`, keeping resize and scroll at 60+ FPS.
pub fn build_wallpaper_shapes_clipped(
    rect: Rect,
    clip_rect: Rect,
    tex: &TextureHandle,
    mode: &str,
    alpha: u8,
) -> Vec<egui::Shape> {
    if rect.width() <= 1.0 || rect.height() <= 1.0 || !rect.intersects(clip_rect) {
        return Vec::new();
    }
    let vis = rect.intersect(clip_rect);
    let tint = Color32::from_rgba_unmultiplied(alpha, alpha, alpha, alpha);
    let mode_lc = mode.trim().to_ascii_lowercase();
    let tex_sz = tex.size_vec2();
    let tw = tex_sz.x.max(16.0_f32);
    let th = tex_sz.y.max(16.0_f32);

    if matches!(mode_lc.as_str(), "repeat-x" | "repeat_x" | "tile-x" | "repeat-x-bottom") {
        let mut mesh = egui::Mesh::with_texture(tex.id());
        let tile_h = th.min(rect.height());
        let y0 = if mode_lc == "repeat-x-bottom" {
            (rect.bottom() - tile_h).max(rect.top())
        } else {
            rect.top()
        };
        if y0 + tile_h < vis.top() || y0 > vis.bottom() {
            return Vec::new();
        }
        let v_max = (tile_h / th).clamp(0.01_f32, 1.0_f32);
        let start_col = ((vis.left() - rect.left()).max(0.0) / tw).floor();
        let mut x = rect.left() + start_col * tw;
        let max_x = vis.right().min(rect.right());
        let mut col_guard = 0usize;
        while x < max_x - 0.5 && col_guard < 96 {
            let tile_w = tw.min(rect.right() - x);
            let u_max = (tile_w / tw).clamp(0.01_f32, 1.0_f32);
            let tile_rect = Rect::from_min_size(Pos2::new(x, y0), Vec2::new(tile_w, tile_h));
            let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(u_max, v_max));
            mesh.add_rect_with_uv(tile_rect, uv, tint);
            x += tile_w;
            col_guard += 1;
        }
        return if mesh.is_empty() { Vec::new() } else { vec![egui::Shape::mesh(mesh)] };
    }

    if matches!(
        mode_lc.as_str(),
        "repeat-y" | "repeat_y" | "tile-y" | "repeat-y-center" | "repeat-y-right"
    ) {
        let mut mesh = egui::Mesh::with_texture(tex.id());
        let tile_w = tw.min(rect.width());
        let x0 = if mode_lc == "repeat-y-center" {
            rect.left() + ((rect.width() - tile_w) * 0.5_f32).max(0.0)
        } else if mode_lc == "repeat-y-right" {
            (rect.right() - tile_w).max(rect.left())
        } else {
            rect.left()
        };
        if x0 + tile_w < vis.left() || x0 > vis.right() {
            return Vec::new();
        }
        let u_max = (tile_w / tw).clamp(0.01_f32, 1.0_f32);
        let start_row = ((vis.top() - rect.top()).max(0.0) / th).floor();
        let mut y = rect.top() + start_row * th;
        let max_y = vis.bottom().min(rect.bottom());
        let mut row_guard = 0usize;
        while y < max_y - 0.5 && row_guard < 96 {
            let tile_h = th.min(rect.bottom() - y);
            let v_max = (tile_h / th).clamp(0.01_f32, 1.0_f32);
            let tile_rect = Rect::from_min_size(Pos2::new(x0, y), Vec2::new(tile_w, tile_h));
            let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(u_max, v_max));
            mesh.add_rect_with_uv(tile_rect, uv, tint);
            y += tile_h;
            row_guard += 1;
        }
        return if mesh.is_empty() { Vec::new() } else { vec![egui::Shape::mesh(mesh)] };
    }

    // CSS `no-repeat` anchored at exact natural pixel size (`top-left`, `top-center`, `top-right`, `bottom-*`, `center`)
    if matches!(
        mode_lc.as_str(),
        "no-repeat"
            | "top-left"
            | "top-center"
            | "top"
            | "top-right"
            | "bottom-left"
            | "bottom-center"
            | "bottom"
            | "bottom-right"
            | "center"
            | "center-center"
    ) {
        let nat_w = tex_sz.x.max(1.0_f32);
        let nat_h = tex_sz.y.max(1.0_f32);
        let draw_w = nat_w.min(rect.width());
        let draw_h = nat_h.min(rect.height());
        let x0 = match mode_lc.as_str() {
            "top-right" | "bottom-right" => (rect.right() - draw_w).max(rect.left()),
            "top-center" | "top" | "bottom-center" | "bottom" | "center" | "center-center" => {
                rect.left() + ((rect.width() - draw_w) * 0.5_f32).max(0.0)
            }
            _ => rect.left(),
        };
        let y0 = match mode_lc.as_str() {
            "bottom-left" | "bottom-center" | "bottom" | "bottom-right" => {
                (rect.bottom() - draw_h).max(rect.top())
            }
            "center" | "center-center" => {
                rect.top() + ((rect.height() - draw_h) * 0.5_f32).max(0.0)
            }
            _ => rect.top(),
        };
        let dst = Rect::from_min_size(Pos2::new(x0, y0), Vec2::new(draw_w, draw_h));
        if !dst.intersects(clip_rect) {
            return Vec::new();
        }
        let u_max = (draw_w / nat_w).clamp(0.01_f32, 1.0_f32);
        let v_max = (draw_h / nat_h).clamp(0.01_f32, 1.0_f32);
        let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(u_max, v_max));
        return vec![egui::Shape::image(tex.id(), dst, uv, tint)];
    }

    if matches!(mode_lc.as_str(), "repeat" | "tile" | "tiled" | "true") {
        let mut mesh = egui::Mesh::with_texture(tex.id());
        let start_row = ((vis.top() - rect.top()).max(0.0) / th).floor();
        let start_col = ((vis.left() - rect.left()).max(0.0) / tw).floor();
        let mut y = rect.top() + start_row * th;
        let max_y = vis.bottom().min(rect.bottom());
        let max_x = vis.right().min(rect.right());
        let mut row_guard = 0usize;
        while y < max_y - 0.5 && row_guard < 64 {
            let tile_h = th.min(rect.bottom() - y);
            let v_max = (tile_h / th).clamp(0.01_f32, 1.0_f32);
            let mut x = rect.left() + start_col * tw;
            let mut col_guard = 0usize;
            while x < max_x - 0.5 && col_guard < 64 {
                let tile_w = tw.min(rect.right() - x);
                let u_max = (tile_w / tw).clamp(0.01_f32, 1.0_f32);
                let tile_rect = Rect::from_min_size(Pos2::new(x, y), Vec2::new(tile_w, tile_h));
                let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(u_max, v_max));
                mesh.add_rect_with_uv(tile_rect, uv, tint);
                x += tile_w;
                col_guard += 1;
            }
            y += tile_h;
            row_guard += 1;
        }
        return if mesh.is_empty() { Vec::new() } else { vec![egui::Shape::mesh(mesh)] };
    }

    let uv = if matches!(mode_lc.as_str(), "stretch" | "fill") {
        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0_f32, 1.0_f32))
    } else {
        let tex_aspect = tw / th;
        let box_aspect = rect.width() / rect.height().max(1.0_f32);
        if (tex_aspect - box_aspect).abs() < 0.01 {
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0_f32, 1.0_f32))
        } else if tex_aspect > box_aspect {
            let vis_u = (box_aspect / tex_aspect).clamp(0.05_f32, 1.0_f32);
            let u0 = (1.0_f32 - vis_u) * 0.5_f32;
            Rect::from_min_max(Pos2::new(u0, 0.0_f32), Pos2::new(u0 + vis_u, 1.0_f32))
        } else {
            let vis_v = (tex_aspect / box_aspect).clamp(0.05_f32, 1.0_f32);
            let v0 = (1.0_f32 - vis_v) * 0.5_f32;
            Rect::from_min_max(Pos2::new(0.0_f32, v0), Pos2::new(1.0_f32, v0 + vis_v))
        }
    };
    let mut mesh = egui::Mesh::with_texture(tex.id());
    mesh.add_rect_with_uv(rect, uv, tint);
    vec![egui::Shape::mesh(mesh)]
}

/// Builds a textured `egui::Shape` clipped to a rounded rectangle matching `radius`
/// (with exact UV mapping so rounded banners/cards never poke square image corners past their border).
pub fn build_rounded_image_shape(
    rect: Rect,
    radius: f32,
    tex_id: egui::TextureId,
    uv: Rect,
    tint: Color32,
) -> egui::Shape {
    let mut mesh = egui::Mesh::with_texture(tex_id);
    let r = radius
        .max(0.0_f32)
        .min(rect.width() * 0.5_f32)
        .min(rect.height() * 0.5_f32);
    if r <= 0.5_f32 || rect.width() <= 1.0_f32 || rect.height() <= 1.0_f32 {
        mesh.add_rect_with_uv(rect, uv, tint);
        return egui::Shape::mesh(mesh);
    }

    let uv_for = |p: Pos2| -> Pos2 {
        let tx = ((p.x - rect.left()) / rect.width()).clamp(0.0_f32, 1.0_f32);
        let ty = ((p.y - rect.top()) / rect.height()).clamp(0.0_f32, 1.0_f32);
        Pos2::new(
            uv.left() + tx * uv.width(),
            uv.top() + ty * uv.height(),
        )
    };

    let center = rect.center();
    mesh.vertices.push(egui::epaint::Vertex {
        pos: center,
        uv: uv_for(center),
        color: tint,
    });

    // 4 rounded corners clockwise: top-right, bottom-right, bottom-left, top-left
    let segs: usize = 6;
    let corners: [(Pos2, f32, f32); 4] = [
        (
            Pos2::new(rect.right() - r, rect.top() + r),
            -std::f32::consts::FRAC_PI_2,
            0.0_f32,
        ),
        (
            Pos2::new(rect.right() - r, rect.bottom() - r),
            0.0_f32,
            std::f32::consts::FRAC_PI_2,
        ),
        (
            Pos2::new(rect.left() + r, rect.bottom() - r),
            std::f32::consts::FRAC_PI_2,
            std::f32::consts::PI,
        ),
        (
            Pos2::new(rect.left() + r, rect.top() + r),
            std::f32::consts::PI,
            std::f32::consts::PI * 1.5_f32,
        ),
    ];

    for (cc, a0, a1) in corners {
        for i in 0..=segs {
            let t = i as f32 / segs as f32;
            let ang = a0 + (a1 - a0) * t;
            let p = Pos2::new(cc.x + r * ang.cos(), cc.y + r * ang.sin());
            mesh.vertices.push(egui::epaint::Vertex {
                pos: p,
                uv: uv_for(p),
                color: tint,
            });
        }
    }

    let perim_count = (mesh.vertices.len() - 1) as u32;
    for i in 0..perim_count {
        let a = 1 + i;
        let b = 1 + ((i + 1) % perim_count);
        mesh.add_triangle(0, a, b);
    }

    egui::Shape::mesh(mesh)
}

pub fn extract_state(root: &SmlNode) -> HashMap<String, String> {
    let mut state = HashMap::new();
    if let Some(s_node) = root.children.iter().find(|c| c.kind == "@state") {
        for (k, v) in &s_node.props {
            state.insert(k.clone(), v.trim_matches('"').to_string());
        }
        for (k, v) in &s_node.attrs {
            state.insert(k.clone(), v.trim_matches('"').to_string());
        }
    }
    state
}

/// Extracts `bullet_style` or `list_style` from an SML node if set.
pub fn node_bullet_style(node: &SmlNode) -> Option<String> {
    node.raw_prop_clean("bullet_style")
        .or_else(|| node.raw_prop_clean("list_style"))
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// Formats a bullet marker for `bullet_style` / `list_style` at 0-based paragraph index `idx`.
pub fn format_bullet_marker(style: Option<&str>, idx: usize) -> String {
    match style
        .map(|s| s.trim().trim_matches('"').to_ascii_lowercase())
        .as_deref()
    {
        None | Some("") | Some("round") | Some("disc") | Some("circle") | Some("true") => {
            "•".to_string()
        }
        Some("square") => "▪".to_string(),
        Some("numbered") | Some("decimal") | Some("number") => format!("{}.", idx + 1),
        Some("triangle") => "▸".to_string(),
        Some("arrow") => "➜".to_string(),
        Some("tick") | Some("check") => "✔".to_string(),
        Some("emoji") | Some("sparkle") => "✨".to_string(),
        Some("alpha") | Some("letter") | Some("letters") => {
            let ch = (b'a' + (idx % 26) as u8) as char;
            format!("{}.", ch)
        }
        Some(other) => other.to_string(),
    }
}

/// Paints a horizontal rule (`divider` / `hr`) supporting `style: "solid"`, `"dashed"`, or `"dotted"`.
pub fn paint_styled_horizontal_line(ui: &mut egui::Ui, node: &SmlNode, default_color: Color32) {
    let style = node
        .raw_prop_clean("style")
        .or_else(|| node.raw_prop_clean("line_style"))
        .unwrap_or_else(|| "solid".to_string())
        .to_ascii_lowercase();
    let thickness = node
        .f32_prop("thickness")
        .or_else(|| node.f32_prop("height"))
        .unwrap_or(1.5_f32)
        .clamp(1.0_f32, 12.0_f32);
    let col = node
        .attr_or_prop("color")
        .or_else(|| node.attr_or_prop("border_color"))
        .map(|c| parse_sml_color(c, default_color))
        .unwrap_or(default_color);

    let avail_w = ui.available_width().max(24.0_f32);
    let (rect, _resp) = ui.allocate_exact_size(
        Vec2::new(avail_w, (thickness + 8.0_f32).max(10.0_f32)),
        egui::Sense::hover(),
    );
    let y = rect.center().y;
    let x0 = rect.left();
    let x1 = rect.right();
    let painter = ui.painter();

    match style.as_str() {
        "dashed" => {
            let dash = (thickness * 5.0_f32).max(9.0_f32);
            let gap = (thickness * 3.0_f32).max(5.0_f32);
            let mut x = x0;
            while x < x1 {
                let seg_end = (x + dash).min(x1);
                painter.line_segment(
                    [Pos2::new(x, y), Pos2::new(seg_end, y)],
                    egui::Stroke::new(thickness, col),
                );
                x += dash + gap;
            }
        }
        "dotted" => {
            let r = (thickness * 0.65_f32).max(1.3_f32);
            let step = (thickness * 3.2_f32).max(6.0_f32);
            let mut x = x0 + r;
            while x <= x1 - r {
                painter.circle_filled(Pos2::new(x, y), r, col);
                x += step;
            }
        }
        _ => {
            painter.line_segment(
                [Pos2::new(x0, y), Pos2::new(x1, y)],
                egui::Stroke::new(thickness, col),
            );
        }
    }
}

/// Splits body paragraphs (or a single long paragraph by words) into `cols` balanced columns
/// for multi-column newspaper/editorial body text layout (`text_columns: 2 | 3`, `column_gap: 18px`).
pub fn split_body_into_columns(paragraphs: &[String], cols: usize) -> Vec<Vec<String>> {
    let cols = cols.clamp(1, 4);
    if cols == 1 || paragraphs.is_empty() {
        return vec![paragraphs.to_vec()];
    }
    if paragraphs.len() >= cols {
        let mut out: Vec<Vec<String>> = vec![Vec::new(); cols];
        let per_col = (paragraphs.len() + cols - 1) / cols;
        for (i, p) in paragraphs.iter().enumerate() {
            let c = (i / per_col).min(cols - 1);
            out[c].push(p.clone());
        }
        return out;
    }
    // Single paragraph (or fewer paragraphs than columns): split words evenly across columns
    let joined = paragraphs.join(" ");
    let words: Vec<&str> = joined.split_whitespace().collect();
    if words.len() < cols {
        return vec![paragraphs.to_vec()];
    }
    let per_col = (words.len() + cols - 1) / cols;
    let mut out: Vec<Vec<String>> = Vec::with_capacity(cols);
    for chunk in words.chunks(per_col) {
        out.push(vec![chunk.join(" ")]);
    }
    out
}

/// Resolves a box `drop_shadow` / `shadow` or outer `glow` into an `egui::epaint::Shadow`.
pub fn node_box_shadow(node: &SmlNode, accent: Color32) -> Option<egui::epaint::Shadow> {
    let has_glow = node.bool_prop("glow", false)
        || node
            .raw_prop_clean("glow")
            .map(|g| {
                let gl = g.trim().to_ascii_lowercase();
                !gl.is_empty() && gl != "false" && gl != "none" && gl != "0"
            })
            .unwrap_or(false);
    if has_glow {
        let glow_col = node
            .attr_or_prop("glow_color")
            .or_else(|| {
                let raw = node.attr_or_prop("glow")?;
                let rl = raw.trim().to_ascii_lowercase();
                if rl == "true" || rl == "1" {
                    None
                } else {
                    Some(raw)
                }
            })
            .map(|c| parse_sml_color(c, accent))
            .unwrap_or(accent);
        return Some(egui::epaint::Shadow {
            offset: Vec2::ZERO,
            blur: 18.0_f32,
            spread: 2.0_f32,
            color: Color32::from_rgba_unmultiplied(glow_col.r(), glow_col.g(), glow_col.b(), 145),
        });
    }

    let has_drop = node.bool_prop("drop_shadow", false)
        || node
            .raw_prop_clean("shadow")
            .map(|s| {
                let sl = s.trim().to_ascii_lowercase();
                !sl.is_empty() && sl != "false" && sl != "none" && sl != "0"
            })
            .unwrap_or(false);
    if has_drop {
        let sh_col = node
            .attr_or_prop("shadow_color")
            .map(|c| parse_sml_color(c, Color32::from_black_alpha(120)))
            .unwrap_or_else(|| Color32::from_black_alpha(120));
        return Some(egui::epaint::Shadow {
            offset: Vec2::new(0.0_f32, 5.0_f32),
            blur: 14.0_f32,
            spread: 1.0_f32,
            color: sh_col,
        });
    }

    None
}

/// Resolves `(text_shadow_color, text_glow_color)` for a node.
pub fn resolve_text_effects(node: &SmlNode, accent: Color32) -> (Option<Color32>, Option<Color32>) {
    let ts = if node.bool_prop("text_shadow", false)
        || node
            .raw_prop_clean("text_shadow")
            .map(|s| {
                let sl = s.trim().to_ascii_lowercase();
                !sl.is_empty() && sl != "false" && sl != "none" && sl != "0"
            })
            .unwrap_or(false)
    {
        let col = node
            .attr_or_prop("text_shadow")
            .and_then(|raw| {
                let rl = raw.trim().to_ascii_lowercase();
                if rl == "true" || rl == "1" {
                    None
                } else {
                    Some(parse_sml_color(raw, Color32::from_black_alpha(175)))
                }
            })
            .unwrap_or_else(|| Color32::from_black_alpha(175));
        Some(col)
    } else {
        None
    };

    let tg = if node.bool_prop("glow", false)
        || node.bool_prop("text_glow", false)
        || node
            .raw_prop_clean("glow")
            .map(|g| {
                let gl = g.trim().to_ascii_lowercase();
                !gl.is_empty() && gl != "false" && gl != "none" && gl != "0"
            })
            .unwrap_or(false)
    {
        let gc = node
            .attr_or_prop("glow_color")
            .or_else(|| {
                let raw = node.attr_or_prop("glow")?;
                let rl = raw.trim().to_ascii_lowercase();
                if rl == "true" || rl == "1" {
                    None
                } else {
                    Some(raw)
                }
            })
            .map(|c| parse_sml_color(c, accent))
            .unwrap_or(accent);
        Some(Color32::from_rgba_unmultiplied(gc.r(), gc.g(), gc.b(), 85))
    } else {
        None
    };

    (ts, tg)
}

/// Paints text shadow and/or glow behind an already-laid-out `egui::Galley`.
pub fn paint_text_effects(
    painter: &egui::Painter,
    pos: Pos2,
    galley: &std::sync::Arc<egui::Galley>,
    text_shadow: Option<Color32>,
    text_glow: Option<Color32>,
) {
    if let Some(glow_col) = text_glow {
        for (dx, dy) in [(-1.5_f32, 0.0), (1.5, 0.0), (0.0, -1.5), (0.0, 1.5)] {
            painter.galley(pos + Vec2::new(dx, dy), galley.clone(), glow_col);
        }
    }
    if let Some(sh_col) = text_shadow {
        painter.galley(pos + Vec2::new(2.0_f32, 2.0_f32), galley.clone(), sh_col);
    }
}

/// Extracts an `.sml` stylesheet reference from a parsed `.space` AST root.
/// Supports `stylesheet: "path.sml"` / `style: "path.sml"` on the root node, or
/// `@stylesheet (src: "path.sml")` / `@stylesheet "path.sml"` / `@style ...`.
pub fn extract_stylesheet_ref(root: &SmlNode) -> Option<String> {
    if let Some(s) = root
        .clean_prop("stylesheet")
        .or_else(|| root.clean_prop("style"))
    {
        let trimmed = s.trim();
        if !trimmed.is_empty() {
            return Some(trimmed.to_string());
        }
    }
    for child in &root.children {
        if child.kind == "@stylesheet" || child.kind == "@style" {
            if let Some(s) = child
                .clean_prop("src")
                .or_else(|| child.clean_prop("href"))
                .or_else(|| child.title.clone())
                .or_else(|| child.body_text.first().cloned())
            {
                let trimmed = s.trim().trim_matches('"').trim_matches('\'');
                if !trimmed.is_empty() {
                    return Some(trimmed.to_string());
                }
            }
        }
    }
    None
}

fn load_stylesheet_text(
    spec: &str,
    base_url: Option<&url::Url>,
    local_file: Option<&std::path::Path>,
) -> Result<(String, String), String> {
    use std::io::Read;
    let trimmed = spec.trim();
    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        let agent = ureq::AgentBuilder::new()
            .timeout_connect(std::time::Duration::from_secs(2))
            .timeout_read(std::time::Duration::from_secs(2))
            .build();
        let resp = agent
            .get(trimmed)
            .call()
            .map_err(|e| format!("Failed to fetch stylesheet '{}': {}", trimmed, e))?;
        let mut buf = String::new();
        resp.into_reader()
            .take(256 * 1024)
            .read_to_string(&mut buf)
            .map_err(|e| format!("Failed to read stylesheet '{}': {}", trimmed, e))?;
        return Ok((buf, trimmed.to_string()));
    }

    if let Some(rest) = trimmed.strip_prefix("file://") {
        let p = std::path::PathBuf::from(rest.replace("%20", " "));
        let text = std::fs::read_to_string(&p)
            .map_err(|e| format!("Could not read stylesheet '{}': {}", p.display(), e))?;
        return Ok((text, p.display().to_string()));
    }

    if let Some(file_p) = local_file {
        let base_dir = file_p.parent().unwrap_or_else(|| std::path::Path::new("."));
        let candidate = if std::path::Path::new(trimmed).is_absolute() {
            std::path::PathBuf::from(trimmed)
        } else {
            base_dir.join(trimmed)
        };
        if candidate.is_file() {
            let text = std::fs::read_to_string(&candidate).map_err(|e| {
                format!("Could not read stylesheet '{}': {}", candidate.display(), e)
            })?;
            return Ok((text, candidate.display().to_string()));
        }
    }

    if let Some(base) = base_url {
        if base.scheme() == "file" {
            if let Ok(base_path) = base.to_file_path() {
                let base_dir = if base_path.is_dir() {
                    base_path.as_path()
                } else {
                    base_path.parent().unwrap_or_else(|| std::path::Path::new("."))
                };
                let candidate = base_dir.join(trimmed);
                if candidate.is_file() {
                    let text = std::fs::read_to_string(&candidate).map_err(|e| {
                        format!("Could not read stylesheet '{}': {}", candidate.display(), e)
                    })?;
                    return Ok((text, candidate.display().to_string()));
                }
            }
        } else if matches!(base.scheme(), "http" | "https") {
            if let Ok(joined) = base.join(trimmed) {
                let url_str = joined.to_string();
                let agent = ureq::AgentBuilder::new()
                    .timeout_connect(std::time::Duration::from_secs(2))
                    .timeout_read(std::time::Duration::from_secs(2))
                    .build();
                let resp = agent
                    .get(&url_str)
                    .call()
                    .map_err(|e| format!("Failed to fetch stylesheet '{}': {}", url_str, e))?;
                let mut buf = String::new();
                resp.into_reader()
                    .take(256 * 1024)
                    .read_to_string(&mut buf)
                    .map_err(|e| format!("Failed to read stylesheet '{}': {}", url_str, e))?;
                return Ok((buf, url_str));
            }
        }
    }

    let direct = std::path::PathBuf::from(trimmed);
    if direct.is_file() {
        let text = std::fs::read_to_string(&direct)
            .map_err(|e| format!("Could not read stylesheet '{}': {}", direct.display(), e))?;
        return Ok((text, direct.display().to_string()));
    }

    Err(format!("Stylesheet '{}' not found", trimmed))
}

fn apply_element_style_rules_recursive(
    nodes: &mut [SmlNode],
    rules: &HashMap<String, (HashMap<String, String>, HashMap<String, String>)>,
) {
    for node in nodes.iter_mut() {
        if !node.kind.starts_with('@') {
            let key = node.kind.to_ascii_lowercase();
            if let Some((rule_attrs, rule_props)) = rules.get(&key) {
                for (k, v) in rule_attrs {
                    node.attrs.entry(k.clone()).or_insert_with(|| v.clone());
                }
                for (k, v) in rule_props {
                    node.props.entry(k.clone()).or_insert_with(|| v.clone());
                }
            }
        }
        if !node.children.is_empty() {
            apply_element_style_rules_recursive(&mut node.children, rules);
        }
    }
}

/// Loads and applies an external `.sml` stylesheet referenced by `root` (if any).
/// - `@theme` properties and root layout/background properties in the stylesheet act as defaults;
///   explicit properties on the `.space` page override them.
/// - Non-`@` element blocks in the stylesheet (e.g. `card (...)`, `button (...)`, `navbar (...)`)
///   provide default `attrs`/`props` for matching elements in the `.space` page.
pub fn apply_sml_stylesheet(
    root: &mut SmlNode,
    base_url: Option<&url::Url>,
    local_file: Option<&std::path::Path>,
) -> Result<Option<String>, String> {
    let Some(spec) = extract_stylesheet_ref(root) else {
        return Ok(None);
    };
    let (raw_css_sml, resolved_label) = load_stylesheet_text(&spec, base_url, local_file)?;

    let mut parser = crate::parser::SmlParser::new(&raw_css_sml);
    let sheet_root = match parser.parse_document() {
        Ok(doc) => doc,
        Err(_) => {
            let mut lossy = crate::parser::SmlParser::new(&raw_css_sml);
            let (recovered, _) = lossy.parse_document_lossy();
            recovered
        }
    };

    // 1. Merge @theme (stylesheet provides base defaults, page @theme overrides)
    if let Some(sheet_theme) = sheet_root.children.iter().find(|c| c.kind == "@theme") {
        if let Some(page_theme) = root.children.iter_mut().find(|c| c.kind == "@theme") {
            for (k, v) in &sheet_theme.attrs {
                page_theme.attrs.entry(k.clone()).or_insert_with(|| v.clone());
            }
            for (k, v) in &sheet_theme.props {
                page_theme.props.entry(k.clone()).or_insert_with(|| v.clone());
            }
        } else {
            root.children.insert(0, sheet_theme.clone());
        }
    }

    // 2. Merge root-level theme/layout props if stylesheet specifies them on its root node
    for key in [
        "bg_image",
        "background_image",
        "wallpaper",
        "bg_mode",
        "bg_repeat",
        "page_margin",
    ] {
        if let Some(val) = sheet_root.attrs.get(key) {
            root.attrs.entry(key.to_string()).or_insert_with(|| val.clone());
        }
        if let Some(val) = sheet_root.props.get(key) {
            root.props.entry(key.to_string()).or_insert_with(|| val.clone());
        }
    }

    // 3. Collect element style presets (e.g. `navbar (...)`, `card (...)`, `button (...)`, `heading (...)`)
    let mut element_rules: HashMap<String, (HashMap<String, String>, HashMap<String, String>)> =
        HashMap::new();
    for child in &sheet_root.children {
        if child.kind.starts_with('@') || child.kind.trim().is_empty() {
            continue;
        }
        let kind_key = child.kind.to_ascii_lowercase();
        let entry = element_rules.entry(kind_key).or_default();
        for (k, v) in &child.attrs {
            entry.0.insert(k.clone(), v.clone());
        }
        for (k, v) in &child.props {
            entry.1.insert(k.clone(), v.clone());
        }
    }

    if !element_rules.is_empty() {
        apply_element_style_rules_recursive(&mut root.children, &element_rules);
    }

    Ok(Some(resolved_label))
}

fn color32_to_hex(c: Color32) -> String {
    if c.a() < 255 {
        format!("rgba({}, {}, {}, {:.2})", c.r(), c.g(), c.b(), c.a() as f32 / 255.0)
    } else {
        format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b())
    }
}

/// Generates a starter `.sml` stylesheet from a `SpaceTheme` so websites can share
/// consistent layout, colours, typography, and component styling across all `.space` pages.
pub fn generate_sml_stylesheet_from_theme(theme: &SpaceTheme) -> String {
    let mode = if theme.is_dark { "dark" } else { "light" };
    let margin_line = theme
        .page_margin
        .map(|pm| format!("        page_margin: \"{}px\"\n", pm.round() as i32))
        .unwrap_or_default();
    let wp_lines = theme
        .bg_image
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .map(|img| {
            format!(
                "        bg_image: \"{}\"\n        bg_mode: \"{}\"\n",
                img.replace('"', "'"),
                theme.bg_mode
            )
        })
        .unwrap_or_default();

    format!(
        "stylesheet \"Site Theme\" {{\n    @theme {{\n        mode: \"{}\"\n        background: \"{}\"\n        surface: \"{}\"\n        accent: \"{}\"\n        link_color: \"{}\"\n        border: \"{}\"\n        text_primary: \"{}\"\n        text_muted: \"{}\"\n        font_heading: \"{}\"\n        font_body: \"{}\"\n        font_size: \"{}px\"\n        heading_size: \"{}px\"\n        subheading_size: \"{}px\"\n{}{}    }}\n\n    navbar (bg: \"{}\", border_color: \"{}\", padding: \"10px\", radius: \"8px\")\n    card (bg: \"{}\", border_color: \"{}\", padding: \"16px\", radius: \"10px\")\n    button (bg: \"{}\", color: \"#ffffff\", padding: \"8px\", radius: \"8px\")\n    heading (color: \"{}\")\n    text (color: \"{}\")\n    container (padding: \"14px\", gap: \"12px\")\n}}\n",
        mode,
        color32_to_hex(theme.background),
        color32_to_hex(theme.surface),
        color32_to_hex(theme.accent),
        color32_to_hex(theme.link_color),
        color32_to_hex(theme.border),
        color32_to_hex(theme.text_primary),
        color32_to_hex(theme.text_muted),
        theme.font_heading,
        theme.font_body,
        theme.font_size.round() as i32,
        theme.heading_size.round() as i32,
        theme.subheading_size.round() as i32,
        margin_line,
        wp_lines,
        color32_to_hex(theme.surface),
        color32_to_hex(theme.border),
        color32_to_hex(theme.surface),
        color32_to_hex(theme.border),
        color32_to_hex(theme.accent),
        color32_to_hex(theme.accent),
        color32_to_hex(theme.text_primary),
    )
}
