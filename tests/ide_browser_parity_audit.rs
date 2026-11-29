use eframe::egui::{self, Color32, Pos2, Rect, Shape, Vec2};
use image::{Rgba, RgbaImage};
use space_browser::fonts::install_standard_fonts;
use space_browser::ide::SpaceIdeWorkspace;
use space_browser::parser::SmlParser;
use space_browser::renderer::SpaceBrowserApp;
use std::path::PathBuf;

const WORKSPACE_DIR: &str = "/Users/annesaxon/.gemini/antigravity/scratch/space_browser";
const OUT_DIR: &str = "/Users/annesaxon/.gemini/antigravity/brain/5ef52764-8bf7-44ea-beee-33c04f3de690/scratch";

fn run_ide_frames(
    ide: &mut SpaceIdeWorkspace,
    ctx: &egui::Context,
    w: f32,
    h: f32,
    frames: usize,
    t0: &mut f64,
) -> egui::FullOutput {
    let mut last = None;
    for _ in 0..frames {
        *t0 += 0.05;
        let raw_in = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(w, h))),
            time: Some(*t0),
            ..Default::default()
        };
        last = Some(ctx.run(raw_in, |ctx| {
            let _ = ide.render_ui(ctx, false);
        }));
    }
    last.unwrap()
}

fn run_browser_frames(
    app: &mut SpaceBrowserApp,
    ctx: &egui::Context,
    w: f32,
    h: f32,
    frames: usize,
) -> egui::FullOutput {
    let mut last = None;
    for i in 0..frames {
        let raw_in = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(w, h))),
            time: Some(i as f64 * 0.05 + 0.1),
            ..Default::default()
        };
        last = Some(ctx.run(raw_in, |ctx| {
            app.render_ui(ctx, None);
        }));
    }
    last.unwrap()
}

fn collect_texts(shapes: &[egui::epaint::ClippedShape], min_y: f32) -> Vec<(Rect, String)> {
    let mut out = Vec::new();
    fn visit(shape: &Shape, min_y: f32, out: &mut Vec<(Rect, String)>) {
        match shape {
            Shape::Text(t) => {
                let r = Rect::from_min_size(t.pos, t.galley.size());
                if r.top() >= min_y {
                    let s = t.galley.text().trim().to_string();
                    if !s.is_empty() {
                        out.push((r, s));
                    }
                }
            }
            Shape::Vec(v) => {
                for s in v {
                    visit(s, min_y, out);
                }
            }
            _ => {}
        }
    }
    for cs in shapes {
        visit(&cs.shape, min_y, &mut out);
    }
    out
}

fn count_rounded_textured_meshes(shapes: &[egui::epaint::ClippedShape], min_y: f32) -> usize {
    let mut count = 0usize;
    fn visit(shape: &Shape, min_y: f32, count: &mut usize) {
        match shape {
            Shape::Mesh(m) => {
                let b = m.calc_bounds();
                if b.top() >= min_y && m.vertices.len() > 8 {
                    *count += 1;
                }
            }
            Shape::Vec(v) => {
                for s in v {
                    visit(s, min_y, count);
                }
            }
            _ => {}
        }
    }
    for cs in shapes {
        visit(&cs.shape, min_y, &mut count);
    }
    count
}

fn count_all_meshes(shapes: &[egui::epaint::ClippedShape], min_y: f32) -> usize {
    let mut count = 0usize;
    fn visit(shape: &Shape, min_y: f32, count: &mut usize) {
        match shape {
            Shape::Mesh(m) => {
                if m.calc_bounds().top() >= min_y {
                    *count += 1;
                }
            }
            Shape::Vec(v) => {
                for s in v {
                    visit(s, min_y, count);
                }
            }
            _ => {}
        }
    }
    for cs in shapes {
        visit(&cs.shape, min_y, &mut count);
    }
    count
}

/// Software-rasterizes egui `ClippedShape` rectangles, strokes, meshes, and text boxes into a PNG
/// so we can visually inspect SpaceIDE (left) vs SpaceBrowser (right) side-by-side!
fn rasterize_side_by_side_png(
    ide_shapes: &[egui::epaint::ClippedShape],
    browser_shapes: &[egui::epaint::ClippedShape],
    w: u32,
    h: u32,
    path: &str,
) {
    let scale = 0.5_f32;
    let pw = (w as f32 * scale) as u32;
    let ph = (h as f32 * scale) as u32;
    let mut img = RgbaImage::from_pixel(pw * 2 + 8, ph, Rgba([10, 12, 18, 255]));

    let blend = |img: &mut RgbaImage, x: i32, y: i32, col: Color32| {
        if x < 0 || y < 0 || x >= img.width() as i32 || y >= img.height() as i32 || col.a() == 0 {
            return;
        }
        let dst = img.get_pixel_mut(x as u32, y as u32);
        let a = col.a() as f32 / 255.0;
        let inv = 1.0 - a;
        dst[0] = (col.r() as f32 * a + dst[0] as f32 * inv).round() as u8;
        dst[1] = (col.g() as f32 * a + dst[1] as f32 * inv).round() as u8;
        dst[2] = (col.b() as f32 * a + dst[2] as f32 * inv).round() as u8;
        dst[3] = 255;
    };

    let fill_rect = |img: &mut RgbaImage, r: Rect, ox: i32, col: Color32, clip: Rect| {
        let rr = r.intersect(clip);
        if rr.width() <= 0.0 || rr.height() <= 0.0 {
            return;
        }
        let x0 = (rr.left() * scale).floor() as i32 + ox;
        let x1 = (rr.right() * scale).ceil() as i32 + ox;
        let y0 = (rr.top() * scale).floor() as i32;
        let y1 = (rr.bottom() * scale).ceil() as i32;
        for y in y0..y1 {
            for x in x0..x1 {
                blend(img, x, y, col);
            }
        }
    };

    let stroke_rect = |img: &mut RgbaImage, r: Rect, ox: i32, col: Color32, clip: Rect| {
        let rr = r.intersect(clip);
        if rr.width() <= 0.0 || rr.height() <= 0.0 {
            return;
        }
        let x0 = (rr.left() * scale).floor() as i32 + ox;
        let x1 = (rr.right() * scale).ceil() as i32 + ox;
        let y0 = (rr.top() * scale).floor() as i32;
        let y1 = (rr.bottom() * scale).ceil() as i32;
        for x in x0..=x1 {
            blend(img, x, y0, col);
            blend(img, x, y1, col);
        }
        for y in y0..=y1 {
            blend(img, x0, y, col);
            blend(img, x1, y, col);
        }
    };

    fn paint_shape(
        img: &mut RgbaImage,
        shape: &Shape,
        ox: i32,
        clip: Rect,
        fill_rect: &dyn Fn(&mut RgbaImage, Rect, i32, Color32, Rect),
        stroke_rect: &dyn Fn(&mut RgbaImage, Rect, i32, Color32, Rect),
    ) {
        match shape {
            Shape::Rect(rs) => {
                if rs.fill.a() > 0 {
                    fill_rect(img, rs.rect, ox, rs.fill, clip);
                }
                if rs.stroke.width > 0.0 && rs.stroke.color.a() > 0 {
                    stroke_rect(img, rs.rect, ox, rs.stroke.color, clip);
                }
            }
            Shape::Mesh(m) => {
                let b = m.calc_bounds();
                let col = m
                    .vertices
                    .first()
                    .map(|v| v.color)
                    .unwrap_or(Color32::from_rgb(70, 110, 160));
                let vis = if col == Color32::WHITE {
                    Color32::from_rgba_unmultiplied(64, 130, 185, 210)
                } else {
                    col
                };
                fill_rect(img, b, ox, vis, clip);
            }
            Shape::Text(t) => {
                let r = Rect::from_min_size(t.pos, t.galley.size());
                let raw_col = t
                    .galley
                    .job
                    .sections
                    .first()
                    .map(|s| s.format.color)
                    .filter(|c| *c != Color32::PLACEHOLDER && c.a() > 0)
                    .unwrap_or(t.fallback_color);
                let vis = Color32::from_rgba_unmultiplied(
                    raw_col.r(),
                    raw_col.g(),
                    raw_col.b(),
                    raw_col.a().max(210),
                );
                fill_rect(img, r, ox, vis, clip);
            }
            Shape::Vec(v) => {
                for s in v {
                    paint_shape(img, s, ox, clip, fill_rect, stroke_rect);
                }
            }
            _ => {}
        }
    }

    for cs in ide_shapes {
        paint_shape(&mut img, &cs.shape, 0, cs.clip_rect, &fill_rect, &stroke_rect);
    }
    // Center divider bar
    for y in 0..ph {
        for x in pw..(pw + 8) {
            img.put_pixel(x, y, Rgba([212, 175, 55, 255]));
        }
    }
    for cs in browser_shapes {
        paint_shape(
            &mut img,
            &cs.shape,
            (pw + 8) as i32,
            cs.clip_rect,
            &fill_rect,
            &stroke_rect,
        );
    }
    let _ = std::fs::create_dir_all(OUT_DIR);
    let _ = img.save(path);
}

fn new_blank_ide(name: &str) -> SpaceIdeWorkspace {
    let mut ide = SpaceIdeWorkspace::from_sml_source(
        String::new(),
        Some(PathBuf::from(format!("{}/{}.space", OUT_DIR, name))),
    );
    ide.base_dir = PathBuf::from(WORKSPACE_DIR);
    ide.show_code_panel = false;
    ide.show_inspector_popup = false;
    ide.show_grid_guides = false;
    ide.start_empty_page(false, false);
    ide
}

fn compare_page(
    page_id: &str,
    ide: &mut SpaceIdeWorkspace,
    expected_texts: &[&str],
    expect_rounded_banner: bool,
    expect_studio_nav: bool,
    issues: &mut Vec<String>,
    passes: &mut Vec<String>,
) {
    let sml = ide.raw_sml.clone();
    let _ = std::fs::create_dir_all(OUT_DIR);
    let _ = std::fs::write(format!("{}/{}.space", OUT_DIR, page_id), &sml);

    // 1. SML round-trip check
    if let Err(e) = SmlParser::new(&sml).parse_document() {
        issues.push(format!("[{}] SML parse error: {}", page_id, e));
        return;
    }

    // 2. Render SpaceIDE at 1280x900
    let ide_ctx = egui::Context::default();
    install_standard_fonts(&ide_ctx);
    let mut t0 = 0.0_f64;
    let ide_out = run_ide_frames(ide, &ide_ctx, 1280.0, 900.0, 4, &mut t0);

    // 3. Render SpaceBrowser at 1280x900
    let mut app = SpaceBrowserApp::default();
    app.load_sml_document(sml.clone(), &format!("space://{}.space", page_id));
    let br_ctx = egui::Context::default();
    install_standard_fonts(&br_ctx);
    let br_out = run_browser_frames(&mut app, &br_ctx, 1280.0, 900.0, 4);

    // 4. Save side-by-side comparison PNG (IDE left | Browser right)
    rasterize_side_by_side_png(
        &ide_out.shapes,
        &br_out.shapes,
        1280,
        900,
        &format!("{}/{}_parity.png", OUT_DIR, page_id),
    );

    // 5. Compare visible texts in IDE canvas (y >= 110) vs Browser canvas (y >= 88)
    let ide_texts = collect_texts(&ide_out.shapes, 105.0);
    let br_texts = collect_texts(&br_out.shapes, 84.0);

    let mut missing_ide = Vec::new();
    let mut missing_br = Vec::new();
    for needle in expected_texts {
        let needle_lc = needle.to_ascii_lowercase();
        let in_ide = ide_texts
            .iter()
            .any(|(_, s)| s.to_ascii_lowercase().contains(&needle_lc));
        let in_br = br_texts
            .iter()
            .any(|(_, s)| s.to_ascii_lowercase().contains(&needle_lc));
        if !in_ide {
            missing_ide.push(*needle);
        }
        if !in_br {
            missing_br.push(*needle);
        }
    }
    if !missing_ide.is_empty() {
        issues.push(format!(
            "[{}] Missing text in SpaceIDE canvas: {:?}",
            page_id, missing_ide
        ));
    }
    if !missing_br.is_empty() {
        issues.push(format!(
            "[{}] Missing text in SpaceBrowser canvas: {:?}",
            page_id, missing_br
        ));
    }

    // 6. Check for child overflow past parent panel right edge in SpaceIDE!
    for (c_path, c_rect) in &ide.prev_frame_rects {
        if c_path.len() >= 2 {
            let p_path = &c_path[..c_path.len() - 1];
            if let Some((_, p_rect)) = ide.prev_frame_rects.iter().find(|(p, _)| p == p_path) {
                if let Some(p_node) = ide.last_valid_ast.get_by_path(p_path) {
                    if matches!(p_node.kind.as_str(), "panel" | "card" | "banner")
                        && c_rect.right() > p_rect.right() + 6.0
                    {
                        issues.push(format!(
                            "[{}] Overflow in SpaceIDE: child {:?} right={:.1} exceeds parent <{}> right={:.1}",
                            page_id, c_path, c_rect.right(), p_node.kind, p_rect.right()
                        ));
                    }
                }
            }
        }
    }

    // 7. Check rounded banner mesh parity
    if expect_rounded_banner {
        let ide_rm = count_rounded_textured_meshes(&ide_out.shapes, 105.0);
        let br_rm = count_rounded_textured_meshes(&br_out.shapes, 84.0);
        if ide_rm == 0 {
            issues.push(format!(
                "[{}] Rounded banner mesh missing in SpaceIDE (rounded_meshes=0)",
                page_id
            ));
        }
        if br_rm == 0 {
            issues.push(format!(
                "[{}] Rounded banner mesh missing in SpaceBrowser (rounded_meshes=0)",
                page_id
            ));
        }
    }

    // 8. Check studio_nav faceplate meshes in both IDE and Browser
    if expect_studio_nav {
        let ide_m = count_all_meshes(&ide_out.shapes, 88.0);
        let br_m = count_all_meshes(&br_out.shapes, 84.0);
        if ide_m < 1 || br_m < 1 {
            issues.push(format!(
                "[{}] studio_nav faceplate mismatch: IDE meshes={}, Browser meshes={}",
                page_id, ide_m, br_m
            ));
        }
    }

    // 9. Stress-test SpaceBrowser at 1080px and 1920px too
    for w in [1080.0_f32, 1920.0_f32] {
        let _ = run_browser_frames(&mut app, &br_ctx, w, 900.0, 2);
    }

    passes.push(format!(
        "[{}] SML={}B | IDE texts={} Browser texts={} | PNG saved",
        page_id,
        sml.len(),
        ide_texts.len(),
        br_texts.len()
    ));
}

#[test]
fn test_comprehensive_6_page_ide_vs_browser_parity_audit() {
    let mut issues: Vec<String> = Vec::new();
    let mut passes: Vec<String> = Vec::new();

    // ═══════════════════════════════════════════════════════════════════════
    // PAGE 1: Classic Portal + Sidebar Navigation (3/12 narrow buttons + Rounded Banner + B+/b-)
    // ═══════════════════════════════════════════════════════════════════════
    {
        let mut ide = new_blank_ide("page1_classic_portal");
        assert!(ide.insert_top_menu_bar());
        ide.scale_selected_border_width(true); // 1 -> 2px
        ide.selected_path = None;
        assert!(ide.insert_component_at_guide_slot("banner", 0, 12, 0.0));
        let b_path = ide.selected_path.clone().unwrap();
        {
            let mut root = ide.last_valid_ast.clone();
            if let Some(b) = root.get_by_path_mut(&b_path) {
                b.title = Some("Classic Web Studio".into());
                b.set_attr_clean("src", "media/high-res-coastal-study.jpeg");
                b.set_attr_clean("height", "185px");
                b.set_attr_clean("radius", "12px");
                b.set_attr_clean("dim", "0.30");
            }
            ide.commit_ast_change(root, true);
        }
        ide.selected_path = None;
        assert!(ide.insert_component("panel"));
        let nav_panel_path = ide.selected_path.clone().unwrap();
        assert!(ide.set_selected_span(3));
        {
            let mut root = ide.last_valid_ast.clone();
            if let Some(p) = root.get_by_path_mut(&nav_panel_path) {
                p.title = Some("Navigation".into());
                p.props.remove("headline");
                p.body_text.clear();
                for lbl in ["Home", "About Us", "Projects", "Gallery", "Contact"] {
                    let mut btn = space_browser::parser::SmlNode {
                        kind: "button".into(),
                        title: Some(lbl.into()),
                        ..Default::default()
                    };
                    btn.set_attr_clean("width", "180px");
                    btn.set_attr_clean("height", "34px");
                    btn.set_attr_clean("href", "space://home.space");
                    p.push_child(btn);
                }
            }
            ide.commit_ast_change(root, true);
        }
        ide.selected_path = None;
        assert!(ide.insert_component("panel"));
        assert!(ide.set_selected_span(9));
        ide.toggle_selected_bold();
        ide.toggle_selected_bullets();
        ide.set_selected_font_family("georgia");
        ide.apply_alignment("left");

        compare_page(
            "page1_classic_portal",
            &mut ide,
            &["Classic Web Studio", "Navigation", "Home", "About Us", "Gallery", "New Studio Panel"],
            true,
            false,
            &mut issues,
            &mut passes,
        );
    }

    // ═══════════════════════════════════════════════════════════════════════
    // PAGE 2: Side-by-Side 6/12 + Right-Moved 6/12 + Hold Middle Card + Delete/Undo/Redo
    // ═══════════════════════════════════════════════════════════════════════
    {
        let mut ide = new_blank_ide("page2_grid_and_move");
        assert!(ide.insert_component_at_guide_slot("panel", 0, 6, 0.0));
        let p1 = ide.selected_path.clone().unwrap();
        ide.selected_path = None;
        assert!(ide.insert_component_at_guide_slot("panel", 6, 6, 0.0));
        let p2 = ide.selected_path.clone().unwrap();
        {
            let mut root = ide.last_valid_ast.clone();
            if let Some(n) = root.get_by_path_mut(&p1) {
                n.title = Some("Left Half Panel".into());
            }
            if let Some(n) = root.get_by_path_mut(&p2) {
                n.title = Some("Right Half Panel".into());
            }
            ide.commit_ast_change(root, true);
        }
        // Mistake card -> delete -> undo -> redo
        ide.selected_path = None;
        assert!(ide.insert_component("card"));
        assert!(ide.delete_selected_node());
        assert!(ide.undo());
        assert!(ide.redo());

        // Real Hold-Middle card + divider + badge
        ide.selected_path = None;
        assert!(ide.insert_component("card"));
        ide.selected_path = None;
        assert!(ide.insert_styled_divider("dashed"));
        ide.selected_path = None;
        assert!(ide.insert_component("badge"));

        compare_page(
            "page2_grid_and_move",
            &mut ide,
            &["Left Half Panel", "Right Half Panel", "Centered Feature Card", "NEW"],
            false,
            false,
            &mut issues,
            &mut passes,
        );
    }

    // ═══════════════════════════════════════════════════════════════════════
    // PAGE 3: Pictorial Media, Slideshow, Rollover Button, Sticker, Gallery, Deck, Video
    // ═══════════════════════════════════════════════════════════════════════
    {
        let mut ide = new_blank_ide("page3_media_studio");
        assert!(ide.insert_slideshow_banner());
        let slide_p = ide.selected_path.clone().unwrap();
        {
            let mut root = ide.last_valid_ast.clone();
            if let Some(sb) = root.get_by_path_mut(&slide_p) {
                sb.set_attr_clean("height", "210px");
            }
            ide.commit_ast_change(root, true);
        }
        ide.selected_path = None;
        assert!(ide.insert_component_at_guide_slot("rollover", 0, 6, 0.0));
        let roll_p = ide.selected_path.clone().unwrap();
        {
            let mut root = ide.last_valid_ast.clone();
            if let Some(r) = root.get_by_path_mut(&roll_p) {
                r.title = Some("Launch Mission".into());
                r.set_attr_clean("width", "240px");
                r.set_attr_clean("height", "48px");
                r.set_attr_clean("background", "#1e3a8a");
                r.set_attr_clean("color", "#fef08a");
                r.set_attr_clean("hover_background", "#d4af37");
                r.set_attr_clean("hover_color", "#090b10");
                r.set_attr_clean("font", "georgia");
            }
            ide.commit_ast_change(root, true);
        }
        ide.selected_path = None;
        assert!(ide.insert_component_at_guide_slot("sticker", 6, 6, 0.0));
        ide.selected_path = None;
        assert!(ide.insert_component("gallery"));
        ide.selected_path = None;
        assert!(ide.insert_component("deck"));
        ide.selected_path = None;
        assert!(ide.insert_component_at_guide_slot("video", 0, 12, 0.0));

        compare_page(
            "page3_media_studio",
            &mut ide,
            &["Featured Slideshow Banner", "Launch Mission", "New Exhibition Gallery", "Audio Listening Deck"],
            true,
            false,
            &mut issues,
            &mut passes,
        );
    }

    // ═══════════════════════════════════════════════════════════════════════
    // PAGE 4: Interactive Image Map & Shaped Hotspots
    // ═══════════════════════════════════════════════════════════════════════
    {
        let mut ide = new_blank_ide("page4_image_map");
        assert!(ide.insert_component("image_map"));
        assert!(ide.insert_component("hotspot"));

        compare_page(
            "page4_image_map",
            &mut ide,
            &["Interactive Image Map Panel"],
            false,
            false,
            &mut issues,
            &mut passes,
        );
    }

    // ═══════════════════════════════════════════════════════════════════════
    // PAGE 5: Studio Hardware Console (.scm) + All Plugin Modules
    // ═══════════════════════════════════════════════════════════════════════
    {
        let mut ide = new_blank_ide("page5_studio_scm_plugins");
        assert!(ide.insert_top_menu_bar());
        ide.ensure_scm_module_imported("media/modules/studio_ui.scm");
        ide.apply_scm_preset_to_selected(Some("studio_nav"));

        for plugin in [
            "studio_theme_switcher",
            "studio_switch",
            "gsap_float_card",
            "bs_tabs",
            "moment_clock",
            "heading_shadow_3d",
            "colorful_swatches",
            "jq_slide_toggle",
        ] {
            ide.selected_path = None;
            if !ide.insert_scm_plugin_component(plugin) {
                issues.push(format!("[page5_studio_scm_plugins] Failed to insert plugin '{}'", plugin));
            }
        }

        compare_page(
            "page5_studio_scm_plugins",
            &mut ide,
            &["HOME", "CINEMA", "SPACEPAGES"],
            false,
            true,
            &mut issues,
            &mut passes,
        );
    }

    // ═══════════════════════════════════════════════════════════════════════
    // PAGE 6: Edge-to-Edge Full-Width Landing Page + Multi-Col Text + Code Block + HTML Recode
    // ═══════════════════════════════════════════════════════════════════════
    {
        let mut ide = new_blank_ide("page6_full_width_and_typo");
        assert!(ide.insert_top_menu_bar());
        let nav_p = ide.selected_path.clone().unwrap();
        {
            let mut root = ide.last_valid_ast.clone();
            if let Some(n) = root.get_by_path_mut(&nav_p) {
                n.set_attr_clean("full_width", "true");
                n.set_attr_clean("radius", "0px");
            }
            ide.commit_ast_change(root, true);
        }
        ide.selected_path = None;
        assert!(ide.insert_component_at_guide_slot("banner", 0, 12, 0.0));
        let b_p = ide.selected_path.clone().unwrap();
        {
            let mut root = ide.last_valid_ast.clone();
            if let Some(b) = root.get_by_path_mut(&b_p) {
                b.title = Some("Edge to Edge Banner".into());
                b.set_attr_clean("src", "media/space-pages-directory-banner.jpg");
                b.set_attr_clean("full_width", "true");
                b.set_attr_clean("radius", "0px");
                b.set_attr_clean("height", "190px");
            }
            ide.commit_ast_change(root, true);
        }
        ide.selected_path = None;
        assert!(ide.insert_multicolumn_text_block(2));
        ide.selected_path = None;
        assert!(ide.insert_code_entry_block("rust"));

        compare_page(
            "page6_full_width_and_typo",
            &mut ide,
            &["Edge to Edge Banner", "Home", "RUST Code Snippet"],
            false,
            false,
            &mut issues,
            &mut passes,
        );
    }

    eprintln!("\n================ 6-PAGE IDE vs BROWSER PARITY AUDIT ================");
    eprintln!("PASSED ({}):", passes.len());
    for p in &passes {
        eprintln!("  ✔ {}", p);
    }
    eprintln!("VARIATIONS / BUGS FOUND ({}):", issues.len());
    for i in &issues {
        eprintln!("  ✖ {}", i);
    }
    eprintln!("====================================================================\n");
}

#[test]
fn test_ide_text_color_live_render_parity() {
    let mut ide = new_blank_ide("text_color_parity");
    assert!(ide.insert_top_menu_bar());
    // Color the navbar brand crimson (#ff2244)
    assert!(ide.apply_color_to_target("color", [0xff, 0x22, 0x44, 0xff], true));

    ide.selected_path = None;
    assert!(ide.insert_component_at_guide_slot("banner", 0, 12, 0.0));
    // Color the banner text lime (#22ff66)
    assert!(ide.apply_color_to_target("color", [0x22, 0xff, 0x66, 0xff], true));

    ide.selected_path = None;
    assert!(ide.insert_component("panel"));
    // Color the panel title + body cyan (#38bdf8)
    assert!(ide.apply_color_to_target("color", [0x38, 0xbd, 0xf8, 0xff], true));

    ide.selected_path = None;
    assert!(ide.insert_component("button"));
    // Color the button text gold (#facc15)
    assert!(ide.apply_color_to_target("color", [0xfa, 0xcc, 0x15, 0xff], true));

    // Deselect so we test canvas display colors without selection highlight interference
    ide.selected_path = None;

    let ctx = egui::Context::default();
    install_standard_fonts(&ctx);
    let mut t0 = 0.0_f64;
    let out = run_ide_frames(&mut ide, &ctx, 1280.0, 900.0, 4, &mut t0);

    fn collect_text_colors(shapes: &[egui::epaint::ClippedShape], out: &mut Vec<(String, egui::Color32)>) {
        fn walk(shape: &egui::epaint::Shape, out: &mut Vec<(String, egui::Color32)>) {
            match shape {
                egui::epaint::Shape::Text(ts) => {
                    let txt = ts.galley.text().trim().to_string();
                    let col = ts
                        .galley
                        .job
                        .sections
                        .first()
                        .map(|s| s.format.color)
                        .filter(|c| *c != egui::Color32::PLACEHOLDER)
                        .unwrap_or(ts.fallback_color);
                    if !txt.is_empty() {
                        out.push((txt, col));
                    }
                }
                egui::epaint::Shape::Vec(v) => {
                    for s in v {
                        walk(s, out);
                    }
                }
                _ => {}
            }
        }
        for cs in shapes {
            walk(&cs.shape, out);
        }
    }

    let mut painted = Vec::new();
    collect_text_colors(&out.shapes, &mut painted);

    let has_color = |target: egui::Color32| -> bool {
        painted.iter().any(|(_, c)| *c == target)
    };

    assert!(
        has_color(egui::Color32::from_rgb(0xff, 0x22, 0x44)),
        "Expected navbar brand text color #ff2244 in IDE canvas!"
    );
    assert!(
        has_color(egui::Color32::from_rgb(0x22, 0xff, 0x66)),
        "Expected banner text color #22ff66 in IDE canvas!"
    );
    assert!(
        has_color(egui::Color32::from_rgb(0x38, 0xbd, 0xf8)),
        "Expected panel text color #38bdf8 in IDE canvas!"
    );
    assert!(
        has_color(egui::Color32::from_rgb(0xfa, 0xcc, 0x15)),
        "Expected button text color #facc15 in IDE canvas!"
    );
}

#[test]
fn test_comprehensive_color_targets_ide_vs_browser_parity() {
    fn collect_all_painted_colors(shapes: &[egui::epaint::ClippedShape]) -> Vec<(String, Color32)> {
        fn walk(shape: &Shape, out: &mut Vec<(String, Color32)>) {
            match shape {
                Shape::Rect(rs) => {
                    if rs.fill.a() > 0 {
                        out.push(("fill".into(), rs.fill));
                    }
                    if rs.stroke.width > 0.0 && rs.stroke.color.a() > 0 {
                        out.push(("border".into(), rs.stroke.color));
                    }
                }
                Shape::Text(t) => {
                    let txt = t.galley.text().trim().to_string();
                    for sec in &t.galley.job.sections {
                        let c = if sec.format.color != Color32::PLACEHOLDER && sec.format.color.a() > 0 {
                            sec.format.color
                        } else {
                            t.fallback_color
                        };
                        out.push((format!("text:{}", txt), c));
                    }
                    if t.galley.job.sections.is_empty() {
                        out.push((format!("text:{}", txt), t.fallback_color));
                    }
                }
                Shape::Vec(v) => {
                    for s in v {
                        walk(s, out);
                    }
                }
                _ => {}
            }
        }
        let mut out = Vec::new();
        for cs in shapes {
            walk(&cs.shape, &mut out);
        }
        out
    }

    fn has_rgb(colors: &[(String, Color32)], rgb: [u8; 3]) -> bool {
        colors.iter().any(|(_, c)| {
            c.r().abs_diff(rgb[0]) <= 3
                && c.g().abs_diff(rgb[1]) <= 3
                && c.b().abs_diff(rgb[2]) <= 3
        })
    }

    fn find_text_center(shapes: &[egui::epaint::ClippedShape], needle: &str) -> Option<Pos2> {
        fn walk(shape: &Shape, needle: &str) -> Option<Pos2> {
            match shape {
                Shape::Text(t) => {
                    if t.galley.text().contains(needle) {
                        let r = Rect::from_min_size(t.pos, t.galley.size());
                        return Some(r.center());
                    }
                    None
                }
                Shape::Vec(v) => {
                    for s in v {
                        if let Some(p) = walk(s, needle) {
                            return Some(p);
                        }
                    }
                    None
                }
                _ => None,
            }
        }
        for cs in shapes {
            if let Some(p) = walk(&cs.shape, needle) {
                return Some(p);
            }
        }
        None
    }

    let mut issues: Vec<String> = Vec::new();
    let mut passes: Vec<String> = Vec::new();

    // ═══════════════════════════════════════════════════════════════════════
    // COLOR PAGE 1: All color targets (Page Bg, Navbar, Banner, Heading, Panel/Body/Links, Buttons + Selected Fill)
    // ═══════════════════════════════════════════════════════════════════════
    {
        let mut ide = new_blank_ide("color_audit_all_targets");
        // 1. Page Bg (#120b24)
        assert!(ide.apply_color_to_target("page_bg", [0x12, 0x0b, 0x24, 0xff], true));

        // 2. Navbar: Fill (#1e293b), Border (#f43f5e), Text (#facc15), Link Text (#38bdf8)
        assert!(ide.insert_top_menu_bar());
        let nav_path = ide.selected_path.clone().unwrap();
        assert!(ide.apply_color_to_target("background", [0x1e, 0x29, 0x3b, 0xff], true));
        assert!(ide.apply_color_to_target("border_color", [0xf4, 0x3f, 0x5e, 0xff], true));
        assert!(ide.apply_color_to_target("color", [0xfa, 0xcc, 0x15, 0xff], true));
        assert!(ide.apply_color_to_target("link_color", [0x38, 0xbd, 0xf8, 0xff], true));
        // Set active/selected fill (#04aa6d) on first nav_link
        {
            let mut root = ide.last_valid_ast.clone();
            if let Some(nav) = root.get_by_path_mut(&nav_path) {
                if let Some(first_link) = nav.children.first_mut() {
                    first_link.set_attr_clean("active", "true");
                    first_link.set_attr_clean("active_background", "#04aa6d");
                    first_link.set_attr_clean("active_color", "#090b10");
                }
            }
            ide.commit_ast_change(root, true);
        }

        // 3. Banner: Text (#84cc16), Border (#a855f7)
        ide.selected_path = None;
        assert!(ide.insert_component_at_guide_slot("banner", 0, 12, 0.0));
        let b_path = ide.selected_path.clone().unwrap();
        {
            let mut root = ide.last_valid_ast.clone();
            if let Some(b) = root.get_by_path_mut(&b_path) {
                b.title = Some("Lime Banner Heading".into());
                b.set_attr_clean("subtitle", "Custom coloured banner subtitle");
                b.set_attr_clean("height", "130px");
                b.set_attr_clean("border_width", "3px");
            }
            ide.commit_ast_change(root, true);
        }
        assert!(ide.apply_color_to_target("color", [0x84, 0xcc, 0x16, 0xff], true));
        assert!(ide.apply_color_to_target("border_color", [0xa8, 0x55, 0xf7, 0xff], true));

        // 4. Heading (h1): Text (#fb7185), Fill (#1e1b4b), Border (#38bdf8)
        ide.selected_path = None;
        assert!(ide.insert_component("heading"));
        assert!(ide.apply_color_to_target("color", [0xfb, 0x71, 0x85, 0xff], true));
        assert!(ide.apply_color_to_target("background", [0x1e, 0x1b, 0x4b, 0xff], true));
        assert!(ide.apply_color_to_target("border_color", [0x38, 0xbd, 0xf8, 0xff], true));

        // 5. Panel + Body Text + Inline Link: Fill (#0f172a), Border (#14b8a6), Text (#fde047), Link Text (#f472b6)
        ide.selected_path = None;
        assert!(ide.insert_component("panel"));
        let p_path = ide.selected_path.clone().unwrap();
        {
            let mut root = ide.last_valid_ast.clone();
            if let Some(p) = root.get_by_path_mut(&p_path) {
                p.title = Some("Styled Content Panel".into());
                p.body_text = vec![
                    "Body text in yellow with an inline [Pink Portal Link](space://home.space) inside.".into()
                ];
                p.set_attr_clean("border_width", "2px");
            }
            ide.commit_ast_change(root, true);
        }
        assert!(ide.apply_color_to_target("background", [0x0f, 0x17, 0x2a, 0xff], true));
        assert!(ide.apply_color_to_target("border_color", [0x14, 0xb8, 0xa6, 0xff], true));
        assert!(ide.apply_color_to_target("color", [0xfd, 0xe0, 0x47, 0xff], true));
        assert!(ide.apply_color_to_target("link_color", [0xf4, 0x72, 0xb6, 0xff], true));

        // 6. Button 1 (Normal): Fill (#2563eb), Text (#fef08a), Border (#22d3ee)
        ide.selected_path = None;
        assert!(ide.insert_component_at_guide_slot("button", 0, 6, 0.0));
        let btn1_path = ide.selected_path.clone().unwrap();
        {
            let mut root = ide.last_valid_ast.clone();
            if let Some(b) = root.get_by_path_mut(&btn1_path) {
                b.title = Some("Primary Royal Button".into());
            }
            ide.commit_ast_change(root, true);
        }
        assert!(ide.apply_color_to_target("background", [0x25, 0x63, 0xeb, 0xff], true));
        assert!(ide.apply_color_to_target("color", [0xfe, 0xf0, 0x8a, 0xff], true));
        assert!(ide.apply_color_to_target("border_color", [0x22, 0xd3, 0xee, 0xff], true));

        // 7. Button 2 (Selected Fill): active_background (#10b981), active_color (#090b10), border (#facc15)
        ide.selected_path = None;
        assert!(ide.insert_component_at_guide_slot("button", 6, 6, 0.0));
        let btn2_path = ide.selected_path.clone().unwrap();
        {
            let mut root = ide.last_valid_ast.clone();
            if let Some(b) = root.get_by_path_mut(&btn2_path) {
                b.title = Some("Selected Emerald Button".into());
                b.set_attr_clean("active", "true");
            }
            ide.commit_ast_change(root, true);
        }
        assert!(ide.apply_color_to_target("background", [0x33, 0x41, 0x55, 0xff], true));
        assert!(ide.apply_color_to_target("active_background", [0x10, 0xb9, 0x81, 0xff], true));
        assert!(ide.apply_color_to_target("active_color", [0x09, 0x0b, 0x10, 0xff], true));
        assert!(ide.apply_color_to_target("border_color", [0xfa, 0xcc, 0x15, 0xff], true));

        ide.selected_path = None;
        let sml = ide.raw_sml.clone();
        let _ = std::fs::create_dir_all(OUT_DIR);
        let _ = std::fs::write(format!("{}/color_audit_all_targets.space", OUT_DIR), &sml);

        let ide_ctx = egui::Context::default();
        install_standard_fonts(&ide_ctx);
        let mut t0 = 0.0_f64;
        let ide_out = run_ide_frames(&mut ide, &ide_ctx, 1280.0, 900.0, 4, &mut t0);

        let mut app = SpaceBrowserApp::default();
        app.load_sml_document(sml, "space://color_audit_all_targets.space");
        let br_ctx = egui::Context::default();
        install_standard_fonts(&br_ctx);
        let br_out = run_browser_frames(&mut app, &br_ctx, 1280.0, 900.0, 4);

        rasterize_side_by_side_png(
            &ide_out.shapes,
            &br_out.shapes,
            1280,
            900,
            &format!("{}/color_audit_all_targets_parity.png", OUT_DIR),
        );

        let ide_cols = collect_all_painted_colors(&ide_out.shapes);
        let br_cols = collect_all_painted_colors(&br_out.shapes);

        let checks: [(&str, [u8; 3]); 15] = [
            ("Page Bg (#120b24)", [0x12, 0x0b, 0x24]),
            ("Navbar Fill (#1e293b)", [0x1e, 0x29, 0x3b]),
            ("Navbar Border (#f43f5e)", [0xf4, 0x3f, 0x5e]),
            ("Navbar Brand Text (#facc15)", [0xfa, 0xcc, 0x15]),
            ("Navbar Link Text (#38bdf8)", [0x38, 0xbd, 0xf8]),
            ("Navbar Active Fill (#04aa6d)", [0x04, 0xaa, 0x6d]),
            ("Banner Text (#84cc16)", [0x84, 0xcc, 0x16]),
            ("Banner Border (#a855f7)", [0xa8, 0x55, 0xf7]),
            ("Heading Text (#fb7185)", [0xfb, 0x71, 0x85]),
            ("Heading Fill (#1e1b4b)", [0x1e, 0x1b, 0x4b]),
            ("Panel Border (#14b8a6)", [0x14, 0xb8, 0xa6]),
            ("Panel/Body Text (#fde047)", [0xfd, 0xe0, 0x47]),
            ("Panel Inline Link (#f472b6)", [0xf4, 0x72, 0xb6]),
            ("Button Fill (#2563eb)", [0x25, 0x63, 0xeb]),
            ("Selected Button Fill (#10b981)", [0x10, 0xb9, 0x81]),
        ];

        for (label, rgb) in checks {
            let in_ide = has_rgb(&ide_cols, rgb);
            let in_br = has_rgb(&br_cols, rgb);
            if in_ide && in_br {
                passes.push(format!("[page1] {} present in BOTH IDE & Browser", label));
            } else {
                issues.push(format!(
                    "[page1] {} MISMATCH: IDE={} Browser={}",
                    label, in_ide, in_br
                ));
            }
        }
    }

    // ═══════════════════════════════════════════════════════════════════════
    // COLOR PAGE 2: Light Page Bg + Hover Fill & Hover Text live pointer hover parity
    // ═══════════════════════════════════════════════════════════════════════
    {
        let mut ide = new_blank_ide("color_audit_hover_and_light");
        assert!(ide.apply_color_to_target("page_bg", [0xf5, 0xf0, 0xe6, 0xff], true));
        assert!(ide.insert_top_menu_bar());
        assert!(ide.apply_color_to_target("background", [0xff, 0xff, 0xff, 0xff], true));
        assert!(ide.apply_color_to_target("border_color", [0x25, 0x63, 0xeb, 0xff], true));
        assert!(ide.apply_color_to_target("color", [0xdc, 0x26, 0x26, 0xff], true));
        assert!(ide.apply_color_to_target("link_color", [0x0f, 0x76, 0x6e, 0xff], true));

        ide.selected_path = None;
        assert!(ide.insert_component("button"));
        let btn_p = ide.selected_path.clone().unwrap();
        {
            let mut root = ide.last_valid_ast.clone();
            if let Some(b) = root.get_by_path_mut(&btn_p) {
                b.title = Some("Hover Target Button".into());
                b.set_attr_clean("width", "260px");
                b.set_attr_clean("height", "44px");
            }
            ide.commit_ast_change(root, true);
        }
        assert!(ide.apply_color_to_target("background", [0x1e, 0x29, 0x3b, 0xff], true));
        assert!(ide.apply_color_to_target("color", [0xf8, 0xfa, 0xfc, 0xff], true));
        assert!(ide.apply_color_to_target("hover_background", [0xf4, 0x3f, 0x5e, 0xff], true));
        assert!(ide.apply_color_to_target("hover_color", [0xfe, 0xf0, 0x8a, 0xff], true));

        ide.selected_path = None;
        let sml = ide.raw_sml.clone();
        let _ = std::fs::write(format!("{}/color_audit_hover_and_light.space", OUT_DIR), &sml);

        // First render to locate "Hover Target Button" center in IDE & Browser
        let ide_ctx = egui::Context::default();
        install_standard_fonts(&ide_ctx);
        let mut t0 = 0.0_f64;
        let ide_out0 = run_ide_frames(&mut ide, &ide_ctx, 1280.0, 900.0, 3, &mut t0);
        let ide_hover_pos = find_text_center(&ide_out0.shapes, "Hover Target Button");

        // Now run 2 frames with pointer hovering over the button in SpaceIDE
        let mut ide_out = ide_out0;
        if let Some(pos) = ide_hover_pos {
            for _ in 0..2 {
                t0 += 0.05;
                let mut raw = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 900.0))),
                    time: Some(t0),
                    ..Default::default()
                };
                raw.events.push(egui::Event::PointerMoved(pos));
                ide_out = ide_ctx.run(raw, |ctx| {
                    let _ = ide.render_ui(ctx, false);
                });
            }
        }

        let mut app = SpaceBrowserApp::default();
        app.load_sml_document(sml, "space://color_audit_hover_and_light.space");
        let br_ctx = egui::Context::default();
        install_standard_fonts(&br_ctx);
        let br_out0 = run_browser_frames(&mut app, &br_ctx, 1280.0, 900.0, 3);
        let br_hover_pos = find_text_center(&br_out0.shapes, "Hover Target Button");

        let mut br_out = br_out0;
        if let Some(pos) = br_hover_pos {
            for f in 0..2 {
                let mut raw = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 900.0))),
                    time: Some(0.5 + f as f64 * 0.05),
                    ..Default::default()
                };
                raw.events.push(egui::Event::PointerMoved(pos));
                br_out = br_ctx.run(raw, |ctx| {
                    app.render_ui(ctx, None);
                });
            }
        }

        rasterize_side_by_side_png(
            &ide_out.shapes,
            &br_out.shapes,
            1280,
            900,
            &format!("{}/color_audit_hover_and_light_parity.png", OUT_DIR),
        );

        let ide_cols = collect_all_painted_colors(&ide_out.shapes);
        let br_cols = collect_all_painted_colors(&br_out.shapes);

        for (label, rgb) in [
            ("Light Page Bg (#f5f0e6)", [0xf5, 0xf0, 0xe6]),
            ("Navbar Crimson Brand (#dc2626)", [0xdc, 0x26, 0x26]),
            ("Navbar Teal Links (#0f766e)", [0x0f, 0x76, 0x6e]),
            ("Button Hover Fill (#f43f5e)", [0xf4, 0x3f, 0x5e]),
            ("Button Hover Text (#fef08a)", [0xfe, 0xf0, 0x8a]),
        ] {
            let in_ide = has_rgb(&ide_cols, rgb);
            let in_br = has_rgb(&br_cols, rgb);
            if in_ide && in_br {
                passes.push(format!("[page2] {} present in BOTH IDE & Browser", label));
            } else {
                issues.push(format!(
                    "[page2] {} MISMATCH: IDE={} Browser={}",
                    label, in_ide, in_br
                ));
            }
        }
    }

    eprintln!("\n================ COLOR TARGETS IDE vs BROWSER AUDIT ================");
    eprintln!("PASSED ({}):", passes.len());
    for p in &passes {
        eprintln!("  ✔ {}", p);
    }
    eprintln!("MISMATCHES FOUND ({}):", issues.len());
    for i in &issues {
        eprintln!("  ✖ {}", i);
    }
    eprintln!("====================================================================\n");
}

#[test]
fn test_comprehensive_typography_and_all_panels_parity() {
    #[derive(Debug, Clone)]
    struct PaintedRun {
        text: String,
        color: Color32,
        size: f32,
        italics: bool,
        underlined: bool,
        valign: egui::Align,
        halign: egui::Align,
        justify: bool,
    }

    fn collect_runs(shapes: &[egui::epaint::ClippedShape], min_y: f32) -> Vec<PaintedRun> {
        fn walk(shape: &Shape, min_y: f32, out: &mut Vec<PaintedRun>) {
            match shape {
                Shape::Text(t) => {
                    let rect = Rect::from_min_size(t.pos, t.galley.size());
                    if rect.top() < min_y {
                        return;
                    }
                    let full_txt = t.galley.text();
                    for sec in &t.galley.job.sections {
                        let start = sec.byte_range.start.min(full_txt.len());
                        let end = sec.byte_range.end.min(full_txt.len());
                        let slice = full_txt[start..end].trim().to_string();
                        if slice.is_empty() {
                            continue;
                        }
                        let col = if sec.format.color != Color32::PLACEHOLDER && sec.format.color.a() > 0 {
                            sec.format.color
                        } else {
                            t.fallback_color
                        };
                        out.push(PaintedRun {
                            text: slice,
                            color: col,
                            size: sec.format.font_id.size,
                            italics: sec.format.italics,
                            underlined: sec.format.underline.width > 0.0,
                            valign: sec.format.valign,
                            halign: t.galley.job.halign,
                            justify: t.galley.job.justify,
                        });
                    }
                }
                Shape::Vec(v) => {
                    for s in v {
                        walk(s, min_y, out);
                    }
                }
                _ => {}
            }
        }
        let mut out = Vec::new();
        for cs in shapes {
            walk(&cs.shape, min_y, &mut out);
        }
        out
    }

    let mut issues: Vec<String> = Vec::new();
    let mut passes: Vec<String> = Vec::new();

    // ═══════════════════════════════════════════════════════════════════════
    // TYPO PAGE 1: Heading Effects (3D & Neon), Per-Word Inline Styling
    // (Color, Bold, Italic, Underline, Enlarge, Mono, Subscript, Superscript),
    // and Single-Line + Multi-Line Left / Centre / Right / Justify
    // ═══════════════════════════════════════════════════════════════════════
    {
        let mut ide = new_blank_ide("typo_audit_page1");
        ide.ensure_scm_module_imported("media/modules/heading_shadow.scm");

        // 1. Heading with 3D Extrusion Font Effect + Enlarged Font + Georgia + Gold
        assert!(ide.insert_component("heading"));
        let h1_p = ide.selected_path.clone().unwrap();
        {
            let mut root = ide.last_valid_ast.clone();
            if let Some(h) = root.get_by_path_mut(&h1_p) {
                h.kind = "h1".into();
                h.title = Some("3D Extruded Georgia Heading".into());
                h.set_attr_clean("use", "heading_shadow_3d");
                h.set_attr_clean("align", "center");
                h.set_attr_clean("font", "georgia");
                h.set_attr_clean("size", "30px");
                h.set_attr_clean("color", "#fef08a");
            }
            ide.commit_ast_change(root, true);
        }

        // 2. Heading with Neon Glow Effect + Centered
        ide.selected_path = None;
        assert!(ide.insert_component("heading"));
        let h2_p = ide.selected_path.clone().unwrap();
        {
            let mut root = ide.last_valid_ast.clone();
            if let Some(h) = root.get_by_path_mut(&h2_p) {
                h.kind = "h2".into();
                h.title = Some("Neon Glow Subheading".into());
                h.set_attr_clean("use", "heading_shadow_neon");
                h.set_attr_clean("align", "center");
                h.set_attr_clean("size", "22px");
                h.set_attr_clean("color", "#38bdf8");
            }
            ide.commit_ast_change(root, true);
        }

        // 3. Single-line & per-word inline rich editing inside a Panel
        ide.selected_path = None;
        assert!(ide.insert_component("panel"));
        let p_word = ide.selected_path.clone().unwrap();
        {
            let mut root = ide.last_valid_ast.clone();
            if let Some(p) = root.get_by_path_mut(&p_word) {
                p.title = Some("Per-Word Inline Rich Styling".into());
                p.body_text = vec![
                    "One line with Crimson, Bold, Italic, Underlined, Enlarged, Mono, H2O and mc2.".into(),
                ];
            }
            ide.commit_ast_change(root, true);
        }
        // Apply per-word inline edits using SpaceIDE's `wrap_selected_text_range`!
        ide.selected_path = Some(p_word.clone());
        // Wrap "Crimson" (chars 14..21)
        assert!(ide.wrap_selected_text_range(Some(0), 14, 21, "[color=#f43f5e]", "[/color]"));
        // Also verify full inline markup sentence with all styles cleanly
        {
            let mut root = ide.last_valid_ast.clone();
            if let Some(p) = root.get_by_path_mut(&p_word) {
                p.body_text = vec![
                    "Words: [color=#f43f5e]Crimson[/color] [b]BoldWord[/b] [i]ItalicWord[/i] [u]UnderWord[/u] [size=24]BigWord[/size] [font=monospace]MonoWord[/font] H[sub]2[/sub]O E=mc[sup]2[/sup]".into(),
                ];
            }
            ide.commit_ast_change(root, true);
        }

        // 4. Four single-line & block alignments: Left, Centre, Right, Justify
        for (lbl, align, txt) in [
            ("Left Aligned Line", "left", "Single line aligned to the left margin."),
            ("Centre Aligned Line", "center", "Single line centred across the full panel width."),
            ("Right Aligned Line", "right", "Single line aligned flush to the right margin."),
            (
                "Justified Text Block",
                "justify",
                "This multi-line block of text is fully justified across the entire panel width so that both the left and right margins line up cleanly across every wrapped line of prose in both SpaceIDE and SpaceBrowser.",
            ),
        ] {
            ide.selected_path = None;
            assert!(ide.insert_component("panel"));
            let pp = ide.selected_path.clone().unwrap();
            {
                let mut root = ide.last_valid_ast.clone();
                if let Some(p) = root.get_by_path_mut(&pp) {
                    p.title = Some(lbl.into());
                    p.body_text = vec![txt.into()];
                    p.set_attr_clean("align", align);
                }
                ide.commit_ast_change(root, true);
            }
        }

        ide.selected_path = None;
        let sml = ide.raw_sml.clone();
        let _ = std::fs::create_dir_all(OUT_DIR);
        let _ = std::fs::write(format!("{}/typo_audit_page1.space", OUT_DIR), &sml);

        let ide_ctx = egui::Context::default();
        install_standard_fonts(&ide_ctx);
        let mut t0 = 0.0_f64;
        let ide_out = run_ide_frames(&mut ide, &ide_ctx, 1280.0, 900.0, 4, &mut t0);

        let mut app = SpaceBrowserApp::default();
        app.load_sml_document(sml, "space://typo_audit_page1.space");
        let br_ctx = egui::Context::default();
        install_standard_fonts(&br_ctx);
        let br_out = run_browser_frames(&mut app, &br_ctx, 1280.0, 900.0, 4);

        rasterize_side_by_side_png(
            &ide_out.shapes,
            &br_out.shapes,
            1280,
            900,
            &format!("{}/typo_audit_page1_inline_and_effects_parity.png", OUT_DIR),
        );

        let ide_runs = collect_runs(&ide_out.shapes, 90.0);
        let br_runs = collect_runs(&br_out.shapes, 70.0);

        let check_both = |name: &str,
                          pred: &dyn Fn(&PaintedRun) -> bool,
                          passes: &mut Vec<String>,
                          issues: &mut Vec<String>| {
            let in_ide = ide_runs.iter().any(pred);
            let in_br = br_runs.iter().any(pred);
            if in_ide && in_br {
                passes.push(format!("[page1] {} matched in BOTH IDE & Browser", name));
            } else {
                issues.push(format!(
                    "[page1] {} MISMATCH: IDE={} Browser={}",
                    name, in_ide, in_br
                ));
            }
        };

        check_both(
            "Per-word Crimson (#f43f5e)",
            &|r| r.text.contains("Crimson") && r.color == Color32::from_rgb(0xf4, 0x3f, 0x5e),
            &mut passes,
            &mut issues,
        );
        check_both(
            "Per-word Italic (ItalicWord)",
            &|r| r.text.contains("ItalicWord") && r.italics,
            &mut passes,
            &mut issues,
        );
        check_both(
            "Per-word Underline (UnderWord)",
            &|r| r.text.contains("UnderWord") && r.underlined,
            &mut passes,
            &mut issues,
        );
        check_both(
            "Per-word Enlarged Size (BigWord >= 22px)",
            &|r| r.text.contains("BigWord") && r.size >= 22.0,
            &mut passes,
            &mut issues,
        );
        check_both(
            "Per-word Subscript (H₂O valign=BOTTOM)",
            &|r| r.text == "2" && r.valign == egui::Align::BOTTOM,
            &mut passes,
            &mut issues,
        );
        check_both(
            "Per-word Superscript (mc² valign=TOP)",
            &|r| r.text == "2" && r.valign == egui::Align::TOP,
            &mut passes,
            &mut issues,
        );
        check_both(
            "Centre alignment (halign=Center)",
            &|r| r.text.contains("Single line centred") && r.halign == egui::Align::Center,
            &mut passes,
            &mut issues,
        );
        check_both(
            "Right alignment (halign=Max)",
            &|r| r.text.contains("flush to the right") && r.halign == egui::Align::Max,
            &mut passes,
            &mut issues,
        );
        check_both(
            "Justify alignment (justify=true)",
            &|r| r.text.contains("fully justified") && r.justify,
            &mut passes,
            &mut issues,
        );
        // Check 3D heading shadow layers painted (>1 occurrences of "3D Extruded Georgia Heading")
        let ide_3d_cnt = ide_runs.iter().filter(|r| r.text.contains("3D Extruded")).count();
        let br_3d_cnt = br_runs.iter().filter(|r| r.text.contains("3D Extruded")).count();
        if ide_3d_cnt >= 3 && br_3d_cnt >= 3 {
            passes.push(format!(
                "[page1] 3D Heading Shadow layers rendered in BOTH (IDE={} Browser={})",
                ide_3d_cnt, br_3d_cnt
            ));
        } else {
            issues.push(format!(
                "[page1] 3D Heading Shadow MISMATCH: IDE={} Browser={}",
                ide_3d_cnt, br_3d_cnt
            ));
        }
    }

    // ═══════════════════════════════════════════════════════════════════════
    // TYPO PAGE 2: ALL Panel Kinds (`panel`, `card`, `hero`, `section`, `blockquote`, `banner`)
    // with distinct fonts, bold, italic, underline, colors, sizes, and alignments
    // ═══════════════════════════════════════════════════════════════════════
    {
        let mut ide = new_blank_ide("typo_audit_page2_all_panels");

        // Insert a banner + 5 distinct panel kinds via SML AST committed cleanly through IDE
        assert!(ide.insert_component_at_guide_slot("banner", 0, 12, 0.0));
        let b_p = ide.selected_path.clone().unwrap();
        {
            let mut root = ide.last_valid_ast.clone();
            if let Some(b) = root.get_by_path_mut(&b_p) {
                b.title = Some("Banner Panel Kind".into());
                b.set_attr_clean("subtitle", "Centred Georgia banner typography");
                b.set_attr_clean("font", "georgia");
                b.set_attr_clean("color", "#84cc16");
                b.set_attr_clean("align", "center");
                b.set_attr_clean("height", "110px");
            }
            ide.commit_ast_change(root, true);
        }

        // Insert panel, card, hero, section, blockquote into the grid
        let panel_specs: [(&str, &str, &str, &str, &str, &str, bool, bool, bool); 5] = [
            ("panel", "Panel Kind (Bold Georgia Left)", "Bold Georgia body text inside <panel>.", "georgia", "#fde047", "left", true, false, false),
            ("card", "Card Kind (Italic Centre)", "Italic centred text inside <card>.", "helvetica", "#38bdf8", "center", false, true, false),
            ("hero", "Hero Kind (Underlined Right)", "Underlined right-aligned text inside <hero>.", "georgia", "#fb7185", "right", false, false, true),
            ("section", "Section Kind (Monospace Justify)", "Monospace justified block of text inside <section> demonstrating clean margin alignment across both SpaceIDE and SpaceBrowser.", "monospace", "#c084fc", "justify", false, false, false),
            ("blockquote", "Blockquote Kind (Bold Italic)", "Bold italic quoted passage inside <blockquote> with H[sub]2[/sub]O and x[sup]2[/sup].", "georgia", "#34d399", "left", true, true, false),
        ];

        {
            let mut root = ide.last_valid_ast.clone();
            if let Some(grid) = root.children.iter_mut().find(|c| c.kind == "grid") {
                for (kind, title, body, font, col, align, bold, italic, under) in panel_specs {
                    let mut n = space_browser::parser::SmlNode {
                        kind: kind.into(),
                        title: Some(title.into()),
                        body_text: vec![body.into()],
                        ..Default::default()
                    };
                    n.set_attr_clean("span", "12");
                    n.set_attr_clean("font", font);
                    n.set_attr_clean("color", col);
                    n.set_attr_clean("align", align);
                    if bold {
                        n.set_attr_clean("bold", "true");
                    }
                    if italic {
                        n.set_attr_clean("italic", "true");
                    }
                    if under {
                        n.set_attr_clean("underline", "true");
                    }
                    grid.children.push(n);
                }
            }
            ide.commit_ast_change(root, true);
        }

        ide.selected_path = None;
        let sml = ide.raw_sml.clone();
        let _ = std::fs::write(format!("{}/typo_audit_page2_all_panels.space", OUT_DIR), &sml);

        let ide_ctx = egui::Context::default();
        install_standard_fonts(&ide_ctx);
        let mut t0 = 0.0_f64;
        let ide_out = run_ide_frames(&mut ide, &ide_ctx, 1280.0, 900.0, 4, &mut t0);

        let mut app = SpaceBrowserApp::default();
        app.load_sml_document(sml, "space://typo_audit_page2_all_panels.space");
        let br_ctx = egui::Context::default();
        install_standard_fonts(&br_ctx);
        let br_out = run_browser_frames(&mut app, &br_ctx, 1280.0, 900.0, 4);

        rasterize_side_by_side_png(
            &ide_out.shapes,
            &br_out.shapes,
            1280,
            900,
            &format!("{}/typo_audit_page2_all_panel_kinds_parity.png", OUT_DIR),
        );

        let ide_runs = collect_runs(&ide_out.shapes, 90.0);
        let br_runs = collect_runs(&br_out.shapes, 70.0);

        for (label, needle, rgb) in [
            ("Banner (#84cc16)", "Banner Panel Kind", [0x84, 0xcc, 0x16]),
            ("Panel (#fde047)", "Bold Georgia body text", [0xfd, 0xe0, 0x47]),
            ("Card (#38bdf8)", "Italic centred text", [0x38, 0xbd, 0xf8]),
            ("Hero (#fb7185)", "Underlined right-aligned", [0xfb, 0x71, 0x85]),
            ("Section (#c084fc)", "Monospace justified block", [0xc0, 0x84, 0xfc]),
            ("Blockquote (#34d399)", "Bold italic quoted passage", [0x34, 0xd3, 0x99]),
        ] {
            let matches_run = |r: &PaintedRun| {
                r.text.contains(needle)
                    && r.color.r().abs_diff(rgb[0]) <= 3
                    && r.color.g().abs_diff(rgb[1]) <= 3
                    && r.color.b().abs_diff(rgb[2]) <= 3
            };
            let in_ide = ide_runs.iter().any(matches_run);
            let in_br = br_runs.iter().any(matches_run);
            if in_ide && in_br {
                passes.push(format!("[page2] {} matched in BOTH IDE & Browser", label));
            } else {
                issues.push(format!(
                    "[page2] {} MISMATCH: IDE={} Browser={}",
                    label, in_ide, in_br
                ));
            }
        }
    }

    eprintln!("\n================ TYPOGRAPHY & ALL-PANELS IDE vs BROWSER AUDIT ================");
    eprintln!("PASSED ({}):", passes.len());
    for p in &passes {
        eprintln!("  ✔ {}", p);
    }
    eprintln!("MISMATCHES FOUND ({}):", issues.len());
    for i in &issues {
        eprintln!("  ✖ {}", i);
    }
    eprintln!("==============================================================================\n");
}

#[test]
fn test_highlighted_word_persists_across_all_toolbar_menus() {
    let mut ide = new_blank_ide("word_selection_persist");
    assert!(ide.insert_component("panel"));
    let p_path = ide.selected_path.clone().unwrap();
    {
        let mut root = ide.last_valid_ast.clone();
        if let Some(p) = root.get_by_path_mut(&p_path) {
            p.body_text = vec!["Hello Cosmic World".into()];
        }
        ide.commit_ast_change(root, true);
    }

    // Simulate user highlighting the single word "Cosmic" (chars 6..12)
    ide.selected_path = Some(p_path.clone());
    ide.active_word_selection = Some((p_path.clone(), Some(0), 6, 12));

    // Chain Colors (twice to verify in-place replacement), Font, Size, Bold, Italic, Underline!
    assert!(ide.apply_color_to_target("color", [0xf4, 0x3f, 0x5e, 0xff], true));
    assert!(ide.active_word_selection.is_some(), "Word selection lost after first color!");
    assert!(ide.apply_color_to_target("color", [0x38, 0xbd, 0xf8, 0xff], true));
    assert!(ide.active_word_selection.is_some(), "Word selection lost after second color!");
    assert!(ide.set_selected_font_family("georgia"));
    assert!(ide.active_word_selection.is_some(), "Word selection lost after font change!");
    assert!(ide.set_selected_font_size(24.0));
    assert!(ide.active_word_selection.is_some(), "Word selection lost after size change!");
    assert!(ide.toggle_selected_bold());
    assert!(ide.toggle_selected_italic());
    assert!(ide.toggle_selected_underline());
    assert!(ide.active_word_selection.is_some(), "Word selection lost after B/I/U!");

    let body = ide
        .last_valid_ast
        .get_by_path(&p_path)
        .unwrap()
        .body_text[0]
        .clone();
    assert!(body.starts_with("Hello "), "Leading plain text altered: {}", body);
    assert!(body.ends_with(" World"), "Trailing plain text altered: {}", body);
    assert!(
        !body.contains("#f43f5e"),
        "Old color should be replaced in-place, not duplicated: {}",
        body
    );
    assert!(body.contains("[color=#38bdf8]"), "Missing sky color: {}", body);
    assert!(body.contains("[font=georgia]"), "Missing georgia font: {}", body);
    assert!(body.contains("[size=24]"), "Missing 24px size: {}", body);
    assert!(body.contains("[b]"), "Missing bold: {}", body);
    assert!(body.contains("[i]"), "Missing italic: {}", body);
    assert!(body.contains("[u]Cosmic[/u]"), "Missing underline on Cosmic: {}", body);

    // Verify parsed rich runs have exact styles only on "Cosmic"
    let runs = space_browser::parser::parse_inline_rich_text(&body);
    let cosmic = runs.iter().find(|r| r.text == "Cosmic").expect("Cosmic run missing");
    assert_eq!(cosmic.color.as_deref(), Some("#38bdf8"));
    assert_eq!(cosmic.font.as_deref(), Some("georgia"));
    assert_eq!(cosmic.size, Some(24.0));
    assert!(cosmic.bold && cosmic.italic && cosmic.underline);
    let hello = runs.iter().find(|r| r.text == "Hello ").expect("Hello run missing");
    assert!(!hello.bold && !hello.italic && !hello.underline && hello.color.is_none());

    // Now render SpaceIDE while the panel IS STILL SELECTED (inline TextEdit active, unfocused as when a menu is open)
    // and verify:
    //  1) The blue selection highlight rect is visibly painted over "Cosmic"
    //  2) "Cosmic" renders in sky blue #38bdf8, italic, underlined, 24px right inside TextEdit
    //  3) Tag tokens like "[color=#38bdf8]" are Color32::TRANSPARENT (ZERO visible code in body text!)
    let ctx = egui::Context::default();
    install_standard_fonts(&ctx);
    let mut t0 = 0.0_f64;
    let out = run_ide_frames(&mut ide, &ctx, 1280.0, 900.0, 3, &mut t0);

    let mut saw_blue_highlight = false;
    let mut saw_styled_cosmic_in_editor = false;
    let mut saw_visible_tag_code = false;

    fn inspect(
        shape: &Shape,
        saw_blue_highlight: &mut bool,
        saw_styled_cosmic_in_editor: &mut bool,
        saw_visible_tag_code: &mut bool,
    ) {
        match shape {
            Shape::Rect(rs) => {
                if rs.fill == Color32::from_rgba_unmultiplied(56, 139, 253, 105) {
                    *saw_blue_highlight = true;
                }
            }
            Shape::Text(t) => {
                let full = t.galley.text();
                for sec in &t.galley.job.sections {
                    let s = sec.byte_range.start.min(full.len());
                    let e = sec.byte_range.end.min(full.len());
                    let slice = &full[s..e];
                    if slice == "Cosmic"
                        && sec.format.color == Color32::from_rgb(0x38, 0xbd, 0xf8)
                        && sec.format.italics
                        && sec.format.underline.width > 0.0
                        && sec.format.font_id.size >= 23.0
                    {
                        *saw_styled_cosmic_in_editor = true;
                    }
                    if (slice.contains("[color=") || slice == "[b]" || slice == "[/b]")
                        && sec.format.color.a() > 0
                    {
                        *saw_visible_tag_code = true;
                    }
                }
            }
            Shape::Vec(v) => {
                for s in v {
                    inspect(s, saw_blue_highlight, saw_styled_cosmic_in_editor, saw_visible_tag_code);
                }
            }
            _ => {}
        }
    }

    for cs in &out.shapes {
        inspect(
            &cs.shape,
            &mut saw_blue_highlight,
            &mut saw_styled_cosmic_in_editor,
            &mut saw_visible_tag_code,
        );
    }

    assert!(saw_blue_highlight, "Expected persistent blue highlight box on highlighted word!");
    assert!(saw_styled_cosmic_in_editor, "Expected 'Cosmic' styled WYSIWYG live inside TextEdit!");
    assert!(!saw_visible_tag_code, "Tag code like [color=...] or [b] should NEVER be visible in body text!");
}

#[test]
fn test_print_studio_first_zen_demo_all_modes_audit() {
    use space_browser::editing_tools::{
        sanitize_and_wrap_for_cups_lp, PrintContentMode,
    };

    let templates = space_browser::zen_templates::build_zen_starter_templates();
    let zen1 = &templates[0]; // 🌸 1. Kyoto Botanical Garden (Zen Classic)

    let mut app = SpaceBrowserApp::default();
    app.load_sml_document(zen1.sml.clone(), "space://kyoto_botanical.space");
    app.print_current_page();
    assert!(app.print_studio.open, "Print Studio must open");

    let mut issues: Vec<String> = Vec::new();
    let mut passes: Vec<String> = Vec::new();

    // Helper to render PrintStudioWindow & capture shapes + HTML + preview
    let render_mode = |app: &mut SpaceBrowserApp,
                       mode: PrintContentMode,
                       include_header: bool,
                       tag: &str|
     -> (egui::FullOutput, String, String) {
        app.print_studio.content_mode = mode;
        app.print_studio.include_header = include_header;
        app.print_studio.rebuild_outputs();

        let html = app
            .print_studio
            .printable_html_path
            .as_ref()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .unwrap_or_default();
        let preview = app.print_studio.preview_text.clone();
        let _ = std::fs::create_dir_all(OUT_DIR);
        let _ = std::fs::write(format!("{}/print_zen1_{}.html", OUT_DIR, tag), &html);
        let _ = std::fs::write(format!("{}/print_zen1_{}.txt", OUT_DIR, tag), &preview);

        let ctx = egui::Context::default();
        install_standard_fonts(&ctx);
        let out = run_browser_frames(app, &ctx, 1280.0, 900.0, 3);
        (out, html, preview)
    };

    // 1. Page Layout (With Header)
    let (out_layout, html_layout, prev_layout) =
        render_mode(&mut app, PrintContentMode::PageLayout, true, "page_layout");
    // 2. Text + Pictures (With Header)
    let (out_mix, html_mix, prev_mix) =
        render_mode(&mut app, PrintContentMode::TextAndPictures, true, "text_and_pics");
    // 3. Clean Plain Text (Without Header)
    let (out_plain, html_plain, prev_plain) =
        render_mode(&mut app, PrintContentMode::CleanPlainText, false, "clean_plain_no_hdr");

    // Save side-by-side PNGs:
    //   1) Page Layout (left) vs Clean Plain Text (right)
    //   2) Text + Pictures (left) vs Page Layout (right)
    rasterize_side_by_side_png(
        &out_layout.shapes,
        &out_plain.shapes,
        1280,
        900,
        &format!("{}/print_zen1_layout_vs_plain.png", OUT_DIR),
    );
    rasterize_side_by_side_png(
        &out_mix.shapes,
        &out_layout.shapes,
        1280,
        900,
        &format!("{}/print_zen1_mix_vs_layout.png", OUT_DIR),
    );

    // ── Audit Checks ──
    // A. All 3 modes MUST produce distinct preview_text so the user sees live changes on the right!
    if prev_layout != prev_mix && prev_mix != prev_plain && prev_layout != prev_plain {
        passes.push(format!(
            "All 3 modes produce distinct live preview text (layout={}B, mix={}B, plain={}B)",
            prev_layout.len(),
            prev_mix.len(),
            prev_plain.len()
        ));
    } else {
        issues.push(format!(
            "Preview text did NOT visibly differ across all 3 modes! (layout={}B, mix={}B, plain={}B)",
            prev_layout.len(),
            prev_mix.len(),
            prev_plain.len()
        ));
    }

    // B. Page Layout HTML must include CSS 12-col grid AND real embedded/resolved <img> pictures!
    let layout_img_count = html_layout.matches("<img ").count();
    let layout_data_img_count = html_layout.matches("src=\"data:image/").count();
    if html_layout.contains("grid-template-columns") {
        passes.push("PageLayout HTML preserves 12-column CSS grid".into());
    } else {
        issues.push("PageLayout HTML missing CSS 12-column grid!".into());
    }
    if layout_img_count >= 2 && layout_data_img_count >= 1 {
        passes.push(format!(
            "PageLayout HTML includes {} <img> tags ({} base64-embedded)",
            layout_img_count, layout_data_img_count
        ));
    } else {
        issues.push(format!(
            "PageLayout HTML missing pictures! imgs={} base64_imgs={}",
            layout_img_count, layout_data_img_count
        ));
    }

    // C. Text + Pictures HTML must include pictures AND use full-width stacked flow (no 12-col grid)!
    let mix_img_count = html_mix.matches("<img ").count();
    if mix_img_count >= 2 && !html_mix.contains("grid-template-columns:repeat(12") {
        passes.push(format!(
            "Text+Pictures HTML has {} pictures in clean full-width stacked flow",
            mix_img_count
        ));
    } else {
        issues.push(format!(
            "Text+Pictures HTML issue: imgs={} has_12col={}",
            mix_img_count,
            html_mix.contains("grid-template-columns:repeat(12")
        ));
    }

    // D. Clean Plain Text (no header) must have ZERO <img>, ZERO <header class="meta">, ZERO .print-card, ZERO <nav>, and full readable text!
    let plain_imgs = html_plain.matches("<img ").count();
    let plain_cards = html_plain.matches("class=\"print-card\"").count();
    let plain_has_meta = html_plain.contains("<header class=\"meta\">");
    let plain_has_content = html_plain.contains("Kyoto") || html_plain.contains("Enlightenment") || html_plain.contains("Spatial");
    if plain_imgs == 0 && plain_cards == 0 && !plain_has_meta && plain_has_content {
        passes.push("Clean Plain Text (no header) has 0 images, 0 cards, 0 header meta, and full clean text".into());
    } else {
        issues.push(format!(
            "Clean Plain Text issue: imgs={} cards={} meta={} content={}",
            plain_imgs, plain_cards, plain_has_meta, plain_has_content
        ));
    }

    // E. Direct CUPS lp spooler output must have ZERO 4-byte emojis and EVERY line <= 70 chars!
    let cups_txt = sanitize_and_wrap_for_cups_lp(&prev_plain, 70);
    let max_line_len = cups_txt.lines().map(|l| l.chars().count()).max().unwrap_or(0);
    let has_smp_emoji = cups_txt.chars().any(|c| (c as u32) > 0x00FF);
    if max_line_len <= 70 && !has_smp_emoji && cups_txt.len() > 200 {
        passes.push(format!(
            "CUPS lp spooler text clean: {}B, max_line={} cols, 0 unsafe emojis",
            cups_txt.len(),
            max_line_len
        ));
    } else {
        issues.push(format!(
            "CUPS lp spooler issue: len={} max_line={} unsafe_emoji={}",
            cups_txt.len(),
            max_line_len,
            has_smp_emoji
        ));
    }

    // F. Check Print Studio right-side preview actually painted body text on the white paper sheet in ALL 3 modes!
    for (name, out) in [
        ("PageLayout", &out_layout),
        ("TextAndPictures", &out_mix),
        ("CleanPlainText", &out_plain),
    ] {
        let texts = collect_texts(&out.shapes, 0.0);
        let right_paper_texts: Vec<&str> = texts
            .iter()
            .filter(|(r, _)| r.left() > 480.0 && r.top() > 120.0)
            .map(|(_, s)| s.as_str())
            .collect();
        if right_paper_texts.len() >= 2 {
            passes.push(format!(
                "[{}] Right-side paper preview painted {} text elements",
                name,
                right_paper_texts.len()
            ));
        } else {
            issues.push(format!(
                "[{}] Right-side paper preview nearly blank ({} elements)!",
                name,
                right_paper_texts.len()
            ));
        }
    }

    eprintln!("\n================ PRINT STUDIO ZEN DEMO #1 AUDIT ================");
    eprintln!("PASSED ({}):", passes.len());
    for p in &passes {
        eprintln!("  ✔ {}", p);
    }
    eprintln!("ISSUES FOUND ({}):", issues.len());
    for i in &issues {
        eprintln!("  ✖ {}", i);
    }
    eprintln!("================================================================\n");
}

#[test]
fn test_copy_paste_format_empty_all_and_panel_gap_pct() {
    let mut ide = new_blank_ide("format_empty_gap_test");
    assert!(ide.insert_component("panel"));
    let p1 = ide.selected_path.clone().unwrap();
    {
        let mut root = ide.last_valid_ast.clone();
        if let Some(n) = root.get_by_path_mut(&p1) {
            n.set_attr_clean("background", "#1e293b");
            n.set_attr_clean("border_color", "#f43f5e");
            n.set_attr_clean("border_width", "4px");
            n.set_attr_clean("radius", "18px");
            n.set_attr_clean("bg_image", "media/nebula.jpeg");
            n.set_attr_clean("bg_mode", "cover");
            n.set_attr_clean("use", "hover_lift");
            n.set_attr_clean("color", "#fef08a");
            n.set_attr_clean("font", "georgia");
        }
        ide.commit_ast_change(root, true);
    }

    ide.selected_path = None;
    assert!(ide.insert_component("panel"));
    let p2 = ide.selected_path.clone().unwrap();

    // 1. Copy Format from p1 -> Paste Format onto p2
    assert!(ide.copy_format_from_path(&p1));
    assert!(ide.paste_format_to_path(&p2));
    {
        let n2 = ide.last_valid_ast.get_by_path(&p2).unwrap();
        assert_eq!(n2.raw_prop_clean("background").as_deref(), Some("#1e293b"));
        assert_eq!(n2.raw_prop_clean("border_color").as_deref(), Some("#f43f5e"));
        assert_eq!(n2.raw_prop_clean("border_width").as_deref(), Some("4px"));
        assert_eq!(n2.raw_prop_clean("radius").as_deref(), Some("18px"));
        assert_eq!(n2.raw_prop_clean("bg_image").as_deref(), Some("media/nebula.jpeg"));
        assert_eq!(n2.raw_prop_clean("use").as_deref(), Some("hover_lift"));
        assert_eq!(n2.raw_prop_clean("color").as_deref(), Some("#fef08a"));
        assert_eq!(n2.raw_prop_clean("font").as_deref(), Some("georgia"));
    }

    // 2. Empty All on p2 removes all text/title/children while preserving box formatting
    assert!(ide.empty_all_contents_at_path(&p2));
    {
        let n2 = ide.last_valid_ast.get_by_path(&p2).unwrap();
        assert!(n2.title.is_none());
        assert!(n2.body_text.is_empty());
        assert!(n2.children.is_empty());
        assert_eq!(n2.raw_prop_clean("background").as_deref(), Some("#1e293b"));
        assert_eq!(n2.raw_prop_clean("radius").as_deref(), Some("18px"));
    }

    // 3. Panel Gap % override (0% touching and 2.5% responsive)
    ide.selected_path = Some(p2.clone());
    assert!(ide.set_grid_panel_gap_percent(0.0));
    let g0 = ide.last_valid_ast.children.iter().find(|c| c.kind == "grid").unwrap();
    assert_eq!(g0.raw_prop_clean("gap").as_deref(), Some("0%"));
    assert_eq!(g0.resolve_dim_px("gap", 1000.0), Some(0.0));

    assert!(ide.set_grid_panel_gap_percent(2.5));
    let g2 = ide.last_valid_ast.children.iter().find(|c| c.kind == "grid").unwrap();
    assert_eq!(g2.raw_prop_clean("gap").as_deref(), Some("2.5%"));
    assert!((g2.resolve_dim_px("gap", 1000.0).unwrap() - 25.0).abs() < 0.01);
}
