use eframe::egui::{self, Pos2, Rect, Vec2};
use space_browser::dialog_worker::BrowserDialogOutcome;
use space_browser::html_converter::convert_html_to_sml_with_base;
use space_browser::ide::SpaceIdeWorkspace;
use space_browser::image_cache::rasterize_svg_to_rgba;
use space_browser::parser::{strip_optional_markdown_fence, SmlParser};
use space_browser::renderer::SpaceBrowserApp;
use space_browser::spaces::{DEFAULT_SML, SML_REFERENCE_SML};
use std::path::Path;

fn collect_shape_texts(shape: &egui::Shape, out: &mut Vec<(String, Rect)>) {
    match shape {
        egui::Shape::Text(t) => {
            out.push((t.galley.text().to_string(), shape.visual_bounding_rect()));
        }
        egui::Shape::Vec(v) => {
            for s in v {
                collect_shape_texts(s, out);
            }
        }
        _ => {}
    }
}

fn collect_texts_from_output(shapes: &[egui::epaint::ClippedShape]) -> Vec<(String, Rect)> {
    let mut out = Vec::new();
    for cs in shapes {
        collect_shape_texts(&cs.shape, &mut out);
    }
    out
}

fn collect_rounded_rects(
    shape: &egui::Shape,
    out: &mut Vec<(Rect, egui::Rounding, egui::Color32)>,
) {
    match shape {
        egui::Shape::Rect(r) => {
            out.push((r.rect, r.rounding, r.fill));
        }
        egui::Shape::Vec(v) => {
            for s in v {
                collect_rounded_rects(s, out);
            }
        }
        _ => {}
    }
}

/// Representative modern Chrome-UA Google homepage HTML containing every construct
/// that previously caused rendering defects:
/// - `<picture><source ...><img width="500" height="200"></picture>` inside `<div style="display:flex">` + `<noscript>`
/// - `<textarea name="q" role="combobox" placeholder="" title="Search">` inside `<form action="/search" role="search">`
/// - `<input type="file">` + JS `<button type="button">` + decorative `<svg>` inside `<form>`
/// - Closed `<dialog>`, `[popover]`, `<template>`, `role="menu"` (`Add images`, `Add files`, `Create images`, `Canvas`)
/// - `<li class="sbct" role="presentation">` autocomplete row & `<div role="button">` JS chrome
/// - Material Symbols `<svg viewBox="0 -960 960 960">` & empty `<svg width="100%" height="100%"></svg>`
const MODERN_GOOGLE_HTML_FIXTURE: &str = r#"<!DOCTYPE html>
<html lang="en-GB">
<head>
    <title>Google</title>
    <style>
        body { background: #fff; color: #1f1f1f; font-family: Arial, sans-serif; }
        .top-grid { display: grid; grid-template-columns: 1fr 1fr 1fr; }
        .doodle-flex { display: flex; flex-direction: row; justify-content: center; }
        .share-hidden { display: none; }
        .search-shell { background: #fff; border: 1px solid #dadce0; border-radius: 26px; box-shadow: 0 2px 8px rgba(0,0,0,0.08); max-width: 688px; margin-left: auto; margin-right: auto; }
        .search-inner-row { display: flex; }
        .btn-submit { background: #f8f9fa; color: #3c4043; border: 1px solid #f8f9fa; border-radius: 8px; padding: 0 16px; margin-top: 11px; font-size: 14px; }
    </style>
</head>
<body>
    <div class="top-grid">
        <a href="https://about.google/">About</a>
        <a href="https://store.google.com/">Store</a>
        <div id="gb">
            <a href="https://mail.google.com/mail/">Gmail</a>
            <a href="https://www.google.com/imghp">Images</a>
            <a href="https://www.google.co.uk/intl/en/about/products" aria-label="Google apps" role="button">
                <svg viewBox="0 0 24 24" width="24" height="24"><path d="M6,8c1.1,0 2,-0.9 2,-2s-0.9,-2 -2,-2"/></svg>
            </a>
            <a href="https://accounts.google.com/ServiceLogin" aria-label="Sign in">Sign in</a>
        </div>
    </div>

    <div class="doodle-flex">
        <div style="position:relative; text-align:center;">
            <a href="/search?q=Halloween">
                <picture>
                    <source srcset="/logos/doodles/2026/halloween.webp" type="image/webp">
                    <img src="/logos/doodles/2026/halloween.gif" alt="Halloween 2026" width="500" height="200">
                </picture>
            </a>
            <noscript>
                <img src="/logos/doodles/2026/halloween.gif" alt="Halloween 2026" width="500" height="200">
            </noscript>
        </div>
        <div class="share-hidden"><button type="button">Share</button></div>
    </div>

    <form action="/search" method="GET" role="search">
        <div class="search-shell">
            <div class="search-inner-row">
                <div>
                    <svg viewBox="0 0 24 24" width="20" height="20"><path d="M15.5 14h-.79l-.28-.27"/></svg>
                </div>
                <div>
                    <textarea class="gLFyf" id="APjFqb" name="q" rows="1" placeholder="" title="Search" aria-label="Search" role="combobox"></textarea>
                </div>
                <div class="icon-box">
                    <div role="button" aria-label="Search by voice">
                        <svg viewBox="0 -960 960 960"><path d="M480-400q-50 0-85-35t-35-85"/></svg>
                    </div>
                    <button type="button"></button>
                    <input type="file" name="encoded_image">
                </div>
            </div>

            <div role="menu">
                <div role="menuitem">Add images</div>
                <div role="menuitem">Add files</div>
                <div role="menuitem">Create images</div>
                <div role="menuitem">Canvas</div>
            </div>
            <ul>
                <li class="sbct" role="presentation"><span>Autocomplete template</span></li>
            </ul>
        </div>

        <div>
            <center>
                <input class="btn-submit" value="Google Search" aria-label="Google Search" name="btnK" type="submit">
                <input class="btn-submit" value="I'm Feeling Lucky" aria-label="I'm Feeling Lucky" name="btnI" type="submit">
            </center>
        </div>

        <input type="hidden" name="sca_esv" value="83f148050a27f47b">
        <input type="hidden" name="source" value="hp">
    </form>

    <dialog>
        <p>Hidden modal dialog content</p>
        <button>Button</button>
    </dialog>
    <div popover="auto">Hidden popover menu</div>
    <template><button>Template Button</button><div>Add images</div></template>
    <svg width="100%" height="100%"></svg>
</body>
</html>"#;

fn assert_clean_google_sml_and_first_viewport(html: &str, label: &str) {
    let sml = convert_html_to_sml_with_base(html, Some("https://www.google.com/"));
    let ast = SmlParser::new(&sml)
        .parse_document()
        .unwrap_or_else(|e| panic!("{} SML failed to parse: {}\n{}", label, e, sml));
    assert!(!ast.children.is_empty());

    // 1. No SPA popup/menu clutter or mystery unlabeled "Button" pills or blown-up SVG boxes!
    for forbidden in [
        "\"Add images\"",
        "\"Add files\"",
        "\"Create images\"",
        "\"Canvas\"",
        "button \"Button\"",
        "\"Hidden modal dialog content\"",
        "\"Hidden popover menu\"",
        "\"Template Button\"",
        "\"Autocomplete template\"",
        "width: \"300\"",
        "width: \"512\"",
    ] {
        assert!(
            !sml.contains(forbidden),
            "{}: converted SML unexpectedly contained forbidden clutter `{}`:\n{}",
            label,
            forbidden,
            sml
        );
    }

    // 2. Picture logo preserves natural 500x200 dimensions and is NOT trapped in `span: "6"`!
    assert!(
        sml.contains("width: \"500\", height: \"200\""),
        "{}: expected 500x200 Google logo in SML:\n{}",
        label,
        sml
    );
    assert!(
        sml.contains("type: \"search\"") && sml.contains("name: \"q\""),
        "{}: expected search input bound to `q` in SML:\n{}",
        label,
        sml
    );

    // 3. Render multi-frame in headless 1280x800 viewport and verify centered first-viewport layout!
    let mut app = SpaceBrowserApp::default();
    app.load_sml_document(sml.clone(), "https://www.google.com/");
    assert_eq!(app.state_value("q"), Some(""));
    assert_eq!(app.state_value("source"), Some("hp"));

    let ctx = egui::Context::default();
    let viewport = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 800.0));
    let mut last_out = None;
    for frame_i in 0..3 {
        let raw_in = egui::RawInput {
            screen_rect: Some(viewport),
            time: Some(frame_i as f64 * 0.016),
            ..Default::default()
        };
        last_out = Some(ctx.run(raw_in, |ctx| {
            app.render_ui(ctx, None);
        }));
    }
    let out = last_out.expect("rendered frame");
    let texts = collect_texts_from_output(&out.shapes);

    // Search buttons must be visible on the first viewport (`y < 580`) and horizontally centered!
    let gs_btn = texts
        .iter()
        .find(|(t, _)| t.trim() == "Google Search")
        .unwrap_or_else(|| panic!("{}: 'Google Search' button not rendered! Texts: {:?}", label, texts));
    let lucky_btn = texts
        .iter()
        .find(|(t, _)| t.trim() == "I'm Feeling Lucky")
        .unwrap_or_else(|| {
            panic!(
                "{}: 'I'm Feeling Lucky' button not rendered! Texts: {:?}",
                label, texts
            )
        });
    assert!(
        gs_btn.1.center().y < 580.0 && lucky_btn.1.center().y < 580.0,
        "{}: submit buttons pushed off first viewport! gs={:?}, lucky={:?}",
        label,
        gs_btn.1,
        lucky_btn.1
    );
    let pair_mid_x = (gs_btn.1.left() + lucky_btn.1.right()) * 0.5;
    assert!(
        (pair_mid_x - 640.0).abs() < 45.0,
        "{}: submit button pair not centered on 1280px viewport (mid_x = {:.1})",
        label,
        pair_mid_x
    );

    // Rounded search pill (~500px wide, rounding >= 20px) must be visible above submit buttons and centered!
    let mut rects = Vec::new();
    for cs in &out.shapes {
        collect_rounded_rects(&cs.shape, &mut rects);
    }
    let pill = rects
        .iter()
        .find(|(r, rnd, _)| {
            (460.0..=545.0).contains(&r.width())
                && (30.0..=52.0).contains(&r.height())
                && rnd.nw >= 18.0
                && r.center().y < gs_btn.1.top()
        })
        .unwrap_or_else(|| {
            panic!(
                "{}: centered rounded search pill not found above buttons! Rects: {:?}",
                label, rects
            )
        });
    assert!(
        (pill.0.center().x - 640.0).abs() < 32.0,
        "{}: search pill not horizontally centered on 1280px viewport: {:?}",
        label,
        pill.0
    );

    // Zero hidden menu labels or mystery "Button" text painted anywhere on screen!
    for (txt, _) in &texts {
        let trimmed = txt.trim();
        assert!(
            !matches!(
                trimmed,
                "Button" | "Add images" | "Add files" | "Create images" | "Canvas"
            ),
            "{}: unexpected clutter text painted on screen: {:?}",
            label,
            trimmed
        );
    }
}

#[test]
fn test_google_homepage_conversion_and_centered_first_viewport_rendering() {
    // Empty `<svg></svg>` must never rasterize to the fallback slate-blue diamond!
    assert!(
        rasterize_svg_to_rgba("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"100%\" height=\"100%\"></svg>")
            .is_err()
    );

    // Verify portable Chrome-UA Google HTML fixture
    assert_clean_google_sml_and_first_viewport(MODERN_GOOGLE_HTML_FIXTURE, "portable_google_fixture");

    // Also verify live captured `google_live.html` when present in brain scratch
    let live_path = Path::new(
        "/Users/annesaxon/.gemini/antigravity/brain/5ef52764-8bf7-44ea-beee-33c04f3de690/scratch/google_live.html",
    );
    if let Ok(live_html) = std::fs::read_to_string(live_path) {
        assert_clean_google_sml_and_first_viewport(&live_html, "google_live_html");
    }
}

#[test]
fn test_index_sml_md_async_dialog_drag_drop_and_ide_never_crash() {
    let portal_sml = include_str!("../space_sml_website.space");
    let fenced_sml_md = format!("```sml\n{}\n```\n", portal_sml);

    // 1. `strip_optional_markdown_fence` & `SmlParser` parse fenced `.sml.md` cleanly
    let stripped = strip_optional_markdown_fence(&fenced_sml_md).trim();
    assert!(!stripped.starts_with("```") && !stripped.ends_with("```"));
    assert!(stripped.contains("space \"Space-SML.com"));
    let parsed = SmlParser::new(&fenced_sml_md)
        .parse_document()
        .expect("fenced index.sml.md must parse");
    assert!(!parsed.children.is_empty());

    // Write temporary `index.sml.md` to exercise local path resolution, worker dialog, drag-drop & IDE
    let tmp_dir = std::env::temp_dir().join(format!("space_idx_test_{}", std::process::id()));
    std::fs::create_dir_all(&tmp_dir).expect("create temp test dir");
    let idx_md_path = tmp_dir.join("index.sml.md");
    std::fs::write(&idx_md_path, &fenced_sml_md).expect("write temp index.sml.md");

    let mut app = SpaceBrowserApp::default();
    let ctx = egui::Context::default();
    let viewport = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 900.0));

    // 2. Simulate macOS worker-thread file dialog (`AsyncDialogQueue`) delivering `index.sml.md`
    //    between frames (preventing winit's reentrant NSOpenPanel panic!)
    app.dialog_queue.spawn_dialog(Some(ctx.clone()), {
        let chosen = idx_md_path.clone();
        move || Some(BrowserDialogOutcome::OpenDocument(chosen))
    });
    for _ in 0..40 {
        if !app.dialog_queue.is_busy() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }

    for frame_i in 0..3 {
        let raw_in = egui::RawInput {
            screen_rect: Some(viewport),
            time: Some(frame_i as f64 * 0.016),
            ..Default::default()
        };
        let _ = ctx.run(raw_in, |ctx| {
            app.render_ui(ctx, None);
        });
    }
    assert!(
        app.has_valid_ast(),
        "index.sml.md loaded via AsyncDialogQueue must parse without error"
    );
    assert!(app.current_address().ends_with("index.sml.md"));

    // 3. Verify Finder drag-and-drop (`RawInput.dropped_files`) of `index.sml.md` (and brain scratch copy if present)
    let drop_target = Path::new(
        "/Users/annesaxon/.gemini/antigravity/brain/5ef52764-8bf7-44ea-beee-33c04f3de690/scratch/index.sml.md",
    );
    let drop_path = if drop_target.is_file() {
        drop_target.to_path_buf()
    } else {
        idx_md_path.clone()
    };

    let drop_input = egui::RawInput {
        screen_rect: Some(viewport),
        dropped_files: vec![egui::DroppedFile {
            path: Some(drop_path.clone()),
            ..Default::default()
        }],
        ..Default::default()
    };
    let out_drop = ctx.run(drop_input, |ctx| {
        app.render_ui(ctx, None);
    });
    assert!(app.has_valid_ast());
    let drop_texts = collect_texts_from_output(&out_drop.shapes);
    assert!(
        drop_texts
            .iter()
            .any(|(t, _)| t.contains("SPACE MARKUP LANGUAGE") || t.contains("Space-SML.com")),
        "Rendered index.sml.md should display Space Markup heading! Texts: {:?}",
        drop_texts
    );

    // 4. Open Built-in SpaceIDE on `index.sml.md` and render frames without panic!
    app.open_builtin_ide();
    for frame_i in 0..2 {
        let ide_in = egui::RawInput {
            screen_rect: Some(viewport),
            time: Some(1.0 + frame_i as f64 * 0.016),
            ..Default::default()
        };
        let _ = ctx.run(ide_in, |ctx| {
            app.render_ui(ctx, None);
        });
    }

    let _ = std::fs::remove_dir_all(&tmp_dir);
}


fn click_at(ctx: &egui::Context, app: &mut SpaceBrowserApp, viewport: Rect, pos: Pos2) {
    let down = egui::RawInput {
        screen_rect: Some(viewport),
        events: vec![
            egui::Event::PointerMoved(pos),
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        ],
        ..Default::default()
    };
    let _ = ctx.run(down, |ctx| {
        app.render_ui(ctx, None);
    });
    let up = egui::RawInput {
        screen_rect: Some(viewport),
        events: vec![egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }],
        ..Default::default()
    };
    let _ = ctx.run(up, |ctx| {
        app.render_ui(ctx, None);
    });
}

fn render_steady(ctx: &egui::Context, app: &mut SpaceBrowserApp, viewport: Rect) -> egui::FullOutput {
    let mut last = None;
    for _ in 0..3 {
        let inp = egui::RawInput {
            screen_rect: Some(viewport),
            ..Default::default()
        };
        last = Some(ctx.run(inp, |ctx| {
            app.render_ui(ctx, None);
        }));
    }
    last.expect("steady frame")
}

#[test]
fn test_browser_html_does_not_autoconvert_and_recodes_cleanly_in_ide() {
    let tmp_dir = std::env::temp_dir().join(format!("space_html_notice_{}", std::process::id()));
    std::fs::create_dir_all(&tmp_dir).unwrap();
    let html_path = tmp_dir.join("simple_card.html");
    let simple_html = r#"<!DOCTYPE html>
<html>
<head><title>Simple Studio Card</title></head>
<body>
  <h1>Saxon Chamber Notes</h1>
  <p>Simple HTML snippet ready to recode inside SpaceIDE.</p>
  <a href="https://space-sml.com/index.sml">Visit Space-SML</a>
</body>
</html>"#;
    std::fs::write(&html_path, simple_html).unwrap();

    // 1. SpaceBrowser opens `.html` as a clean native `.space` notice instead of converting HTML in-browser!
    let mut app = SpaceBrowserApp::default();
    let ctx = egui::Context::default();
    let viewport = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 900.0));

    let drop_input = egui::RawInput {
        screen_rect: Some(viewport),
        dropped_files: vec![egui::DroppedFile {
            path: Some(html_path.clone()),
            ..Default::default()
        }],
        ..Default::default()
    };
    let _ = ctx.run(drop_input, |ctx| {
        app.render_ui(ctx, None);
    });
    let out = render_steady(&ctx, &mut app, viewport);
    let texts = collect_texts_from_output(&out.shapes);

    assert!(
        texts
            .iter()
            .any(|(t, _)| t.contains("Opened local HTML/PHP in WebView")),
        "Expected native wry WebView status in SpaceBrowser, got: {:?}",
        texts
    );
    assert!(
        !texts
            .iter()
            .any(|(t, _)| t.contains("Saxon Chamber Notes")),
        "SpaceBrowser routes HTML to native WebView instead of auto-converting body to SML!"
    );

    // 2. Verify SpaceIdeWorkspace::recode_html_into_workspace in both full-page and insert-blocks modes!
    let mut ide_sample = SpaceIdeWorkspace::default();
    assert!(ide_sample.recode_html_into_workspace(simple_html, None, false));
    assert!(ide_sample.raw_sml.contains("Saxon Chamber Notes"));
    let mut ide = SpaceIdeWorkspace::default();
    assert!(ide.recode_html_into_workspace(
        "<h2>Recoded Heading</h2><p>Clean paragraph.</p>",
        Some("https://space-sml.com/"),
        false,
    ));
    assert!(ide.raw_sml.contains("Recoded Heading"));
    assert!(SmlParser::new(&ide.raw_sml).parse_document().is_ok());

    assert!(ide.recode_html_into_workspace(
        "<section><h3>Appended Section</h3><p>Inserted block.</p></section>",
        None,
        true,
    ));
    assert!(ide.raw_sml.contains("Recoded Heading"));
    assert!(ide.raw_sml.contains("Appended Section"));
    assert!(SmlParser::new(&ide.raw_sml).parse_document().is_ok());

    let _ = std::fs::remove_dir_all(&tmp_dir);
}


#[test]
fn test_internet2_home_page_video_hero_and_reactive_state() {
    let mut app = SpaceBrowserApp::default();
    assert!(app.has_valid_ast(), "home.space DEFAULT_SML must parse cleanly");

    let ctx = egui::Context::default();
    let viewport = Rect::from_min_size(Pos2::ZERO, Vec2::new(1460.0, 2800.0));
    let out = render_steady(&ctx, &mut app, viewport);
    let texts = collect_texts_from_output(&out.shapes);

    // 1. Verify home.space loads ONLY the Interactive Starship Bridge Command Deck with its top menu bar
    for expected in [
        "INTERNET 2 // STARSHIP BRIDGE",
        "🎬 1080p Cinema",
        "✨ Stardust & GIF Lab",
        "⚡ Space Code & SQL",
        "🎨 Learn SpaceIDE",
        "🌐 Webring & Log",
        "INTERACTIVE STARSHIP BRIDGE COMMAND DECK",
        "INTERNET 2 — WHERE ONLY SPACE IS THE LIMIT",
    ] {
        let exp_low = expected.to_ascii_lowercase();
        assert!(
            texts
                .iter()
                .any(|(t, _)| t.to_ascii_lowercase().contains(&exp_low)),
            "Expected home.space to render {:?}, got texts: {:?}",
            expected,
            texts.iter().map(|(t, _)| t.as_str()).collect::<Vec<_>>()
        );
    }
    assert!(
        !texts
            .iter()
            .any(|(t, _)| t.to_ascii_lowercase().contains("why space code leaves legacy html behind")),
        "home.space should load the Starship Bridge Command Deck on its own (without inline section clutter)"
    );

    // 2. Verify dedicated 1080p Cinema & Stereo Sound Stage page (`space://internet2.space/cinema.space`)
    app.navigate_to("space://internet2.space/cinema.space");
    let out_cinema = render_steady(&ctx, &mut app, viewport);
    let cinema_texts = collect_texts_from_output(&out_cinema.shapes);
    for expected in [
        "1080P GPU CINEMA STAGE",
        "Galaxy Rotating & Text Disintegrating",
        "Cosmic Synth & Stardust Audio Bus",
        "⏱ 4s",
    ] {
        let exp_low = expected.to_ascii_lowercase();
        assert!(
            cinema_texts
                .iter()
                .any(|(t, _)| t.to_ascii_lowercase().contains(&exp_low)),
            "Expected cinema.space to render {:?}",
            expected
        );
    }

    // 3. Verify dedicated Stardust & GIF Lab page (`space://internet2.space/stardust.space`)
    app.navigate_to("space://internet2.space/stardust.space");
    let out_stardust = render_steady(&ctx, &mut app, viewport);
    let stardust_texts = collect_texts_from_output(&out_stardust.shapes);
    for expected in [
        "Interactive GPU Texture Lab",
        "Native Animated GIF Playback",
        "Deep Space Observatory — High-Resolution Cosmic Plates",
        "⏱ 4s",
    ] {
        let exp_low = expected.to_ascii_lowercase();
        assert!(
            stardust_texts
                .iter()
                .any(|(t, _)| t.to_ascii_lowercase().contains(&exp_low)),
            "Expected stardust.space to render {:?}",
            expected
        );
    }

    // 4. Verify dedicated SpaceIDE Visual Website Builder Guide page (`space://internet2.space/ide-guide.space`)
    app.navigate_to("space://internet2.space/ide-guide.space");
    let out_ide_guide = render_steady(&ctx, &mut app, viewport);
    let ide_guide_texts = collect_texts_from_output(&out_ide_guide.shapes);
    for expected in [
        "LEARN SPACEIDE",
        "1. Top Menu Bars & Turning Off the Default Header",
        "2. Uncluttered 'Insert' Dropdown & Pinning the Top Strip",
        "3. '🎨 Zen Pictures' (Next to 'New')",
        "4. Magnetic Vertical Panel Snapping & Clean Panel Labels",
        "5. Gallery Picture Size & Locked Aspect Ratios",
        "6. Main Menu ('☰ Menu'), Hold-Middle Cards & Live SQL Studio",
    ] {
        let exp_low = expected.to_ascii_lowercase();
        assert!(
            ide_guide_texts
                .iter()
                .any(|(t, _)| t.to_ascii_lowercase().contains(&exp_low)),
            "Expected ide-guide.space to render {:?}",
            expected
        );
    }

    // 5. Verify dedicated Space Code & SQL page (`space://internet2.space/code.space`) and 1024px Left Tab Bar clamping
    app.navigate_to("space://internet2.space/code.space");
    app.show_left_tab_bar = true;
    let narrow_vp = Rect::from_min_size(Pos2::ZERO, Vec2::new(1024.0, 2800.0));
    let out_left_bar = render_steady(&ctx, &mut app, narrow_vp);
    let left_bar_texts = collect_texts_from_output(&out_left_bar.shapes);
    for (txt, rect) in &left_bar_texts {
        if !txt.trim().is_empty() && rect.is_finite() {
            assert!(
                rect.right() <= narrow_vp.right() + 2.0,
                "Panel text {:?} drifted off right side at 1024px with left tab bar: {:?}",
                txt,
                rect
            );
        }
    }
    assert!(
        left_bar_texts
            .iter()
            .any(|(t, r)| t.to_ascii_lowercase().contains("native declarative sqlite telemetry")
                && r.right() <= narrow_vp.right() + 2.0),
        "SQLite telemetry panel must fit completely inside 1024px viewport with Left Tab Bar open!"
    );
}

#[test]
fn test_space_pages_zero_right_column_overflow_across_viewports() {
    let portal_sml = include_str!("../space_sml_website.space");
    let pages: [(&str, &str, Option<(&str, &str)>); 5] = [
        ("space_sml_website.space", portal_sml, None),
        ("DEFAULT_SML", DEFAULT_SML, None),
        ("SML_REFERENCE_SML(fonts)", SML_REFERENCE_SML, None),
        (
            "SML_REFERENCE_SML(forms)",
            SML_REFERENCE_SML,
            Some(("ref_section", "forms")),
        ),
        (
            "SML_REFERENCE_SML(structures)",
            SML_REFERENCE_SML,
            Some(("ref_section", "structures")),
        ),
    ];

    for (page_name, sml_src, extra_state) in pages {
        for vw in [640.0_f32, 760.0_f32, 860.0_f32, 1024.0_f32, 1280.0_f32, 1460.0_f32] {
            let mut app = SpaceBrowserApp::default();
            app.load_sml_document(sml_src.to_string(), "https://space-sml.com/index.sml");
            if let Some((k, v)) = extra_state {
                app.set_state_value(k, v);
            }
            assert!(app.has_valid_ast(), "{} failed to parse", page_name);

            let ctx = egui::Context::default();
            // Tall viewport (3600px) so every row of the 12-column grid renders without vertical culling
            let viewport = Rect::from_min_size(Pos2::ZERO, Vec2::new(vw, 3600.0));
            let out = render_steady(&ctx, &mut app, viewport);

            // 1. Verify Top Menu Bar Row 1 & Row 2 rightmost controls stay strictly on-screen (unclipped!)
            let all_texts = collect_texts_from_output(&out.shapes);
            let expected_studio = if vw < 860.0 { "</>" } else { "</> Studio" };
            let studio_rect = all_texts
                .iter()
                .find(|(t, r)| r.top() < 60.0 && t.trim() == expected_studio)
                .unwrap_or_else(|| {
                    panic!(
                        "{} @ vw={}: rightmost Row 1 pill '{}' missing! Top texts: {:?}",
                        page_name,
                        vw,
                        expected_studio,
                        all_texts
                            .iter()
                            .filter(|(_, r)| r.top() < 90.0)
                            .collect::<Vec<_>>()
                    )
                })
                .1;
            assert!(
                studio_rect.right() <= vw - 6.0,
                "{} @ vw={}: Top Menu Bar Row 1 '{}' ran off right edge! studio_rect={:?}",
                page_name,
                vw,
                expected_studio,
                studio_rect
            );

            let zoom_plus_rect = all_texts
                .iter()
                .find(|(t, r)| r.top() >= 20.0 && r.bottom() <= 115.0 && t.trim() == "+")
                .unwrap_or_else(|| {
                    panic!(
                        "{} @ vw={}: missing Row 2 '+' pill! Header texts: {:?}",
                        page_name,
                        vw,
                        all_texts
                            .iter()
                            .filter(|(_, r)| r.top() < 120.0)
                            .collect::<Vec<_>>()
                    )
                })
                .1;
            assert!(
                zoom_plus_rect.right() <= vw - 6.0,
                "{} @ vw={}: Top Menu Bar Row 2 '+' ran off right edge! rect={:?}",
                page_name,
                vw,
                zoom_plus_rect
            );

            // 2. Verify UNCLIPPED rects inside CentralPanel (`y >= 75 && y <= 3550`) never run off right edge!
            for cs in &out.shapes {
                let is_inner_horiz_clip = cs.clip_rect.width() < vw - 64.0;

                let mut texts = Vec::new();
                collect_shape_texts(&cs.shape, &mut texts);
                for (txt, rect) in texts {
                    if rect.top() < 78.0 || rect.bottom() > 3550.0 || txt.trim().is_empty() {
                        continue;
                    }
                    if is_inner_horiz_clip {
                        // Inside a horizontal ScrollArea (e.g. sql_table / code block) or single-line TextEdit clip:
                        // the container's own clip_rect must stay cleanly inside the viewport margin!
                        assert!(
                            cs.clip_rect.right() <= vw - 14.0,
                            "{} @ vw={}: inner horizontally-clipped widget container overflowed right margin! txt={:?}, clip={:?}",
                            page_name,
                            vw,
                            txt,
                            cs.clip_rect
                        );
                    } else {
                        assert!(
                            rect.right() <= vw - 12.0,
                            "{} @ vw={}: unclipped text {:?} ran off right side! rect={:?}, clip={:?}",
                            page_name,
                            vw,
                            txt,
                            rect,
                            cs.clip_rect
                        );
                    }
                }

                let mut rects = Vec::new();
                collect_rounded_rects(&cs.shape, &mut rects);
                for (rect, _, _) in rects {
                    if rect.top() < 78.0 || rect.bottom() > 3550.0 || rect.width() >= vw - 2.0 {
                        continue;
                    }
                    // Allow the thin flush right-edge vertical scrollbar rail/thumb (`x <= vw`)!
                    if rect.width() <= 12.0 && rect.left() >= vw - 14.0 && rect.right() <= vw + 0.5 {
                        continue;
                    }
                    if is_inner_horiz_clip {
                        assert!(
                            cs.clip_rect.right() <= vw - 14.0,
                            "{} @ vw={}: inner clip rect overflowed right margin! rect={:?}, clip={:?}",
                            page_name,
                            vw,
                            rect,
                            cs.clip_rect
                        );
                    } else {
                        assert!(
                            rect.right() <= vw - 14.0,
                            "{} @ vw={}: unclipped card/widget rect ran off right side! rect={:?}, clip={:?}",
                            page_name,
                            vw,
                            rect,
                            cs.clip_rect
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn test_space_sml_com_index_sml_all_buttons_and_links_work() {
    let portal_sml = include_str!("../space_sml_website.space");
    let mut app = SpaceBrowserApp::default();
    app.load_sml_document(portal_sml.to_string(), "https://space-sml.com/index.sml");

    let ctx = egui::Context::default();
    let viewport = Rect::from_min_size(Pos2::ZERO, Vec2::new(1360.0, 3600.0));

    // 1. Initial render: all sections visible (`section_filter == "all"`)
    let out0 = render_steady(&ctx, &mut app, viewport);
    let texts0 = collect_texts_from_output(&out0.shapes);
    assert_eq!(app.state_value("section_filter"), Some("all"));

    // 2. Click `"Focus: SpaceBrowser"` -> filters to SpaceBrowser section!
    let btn_browser = texts0
        .iter()
        .find(|(t, _)| t.trim() == "Focus: SpaceBrowser")
        .expect("Focus: SpaceBrowser button")
        .1;
    click_at(&ctx, &mut app, viewport, btn_browser.center());
    let out_b = render_steady(&ctx, &mut app, viewport);
    let texts_b = collect_texts_from_output(&out_b.shapes);
    assert_eq!(app.state_value("section_filter"), Some("browser"));
    assert!(texts_b
        .iter()
        .any(|(t, _)| t.to_ascii_uppercase().contains("NATIVE RUST CLIENT // SPACEBROWSER")));
    assert!(!texts_b
        .iter()
        .any(|(t, _)| t.to_ascii_uppercase().contains("OPERATING SYSTEM ROADMAP // LINUX SPACE-MINT")));

    // 3. Click `"Focus: SpaceIDE"` -> filters to SpaceIDE section!
    let btn_ide = texts_b
        .iter()
        .find(|(t, _)| t.trim() == "Focus: SpaceIDE")
        .expect("Focus: SpaceIDE button")
        .1;
    click_at(&ctx, &mut app, viewport, btn_ide.center());
    let out_i = render_steady(&ctx, &mut app, viewport);
    let texts_i = collect_texts_from_output(&out_i.shapes);
    assert_eq!(app.state_value("section_filter"), Some("ide"));
    assert!(texts_i
        .iter()
        .any(|(t, _)| t.to_ascii_uppercase().contains("VISUAL + CODE STUDIO // SPACEIDE")));
    assert!(!texts_i
        .iter()
        .any(|(t, _)| t.to_ascii_uppercase().contains("NATIVE RUST CLIENT // SPACEBROWSER")));

    // 4. Click `"Focus: Space-Mint Linux"` -> filters to Space-Mint OS section!
    let btn_mint = texts_i
        .iter()
        .find(|(t, _)| t.trim() == "Focus: Space-Mint Linux")
        .expect("Focus: Space-Mint Linux button")
        .1;
    click_at(&ctx, &mut app, viewport, btn_mint.center());
    let out_m = render_steady(&ctx, &mut app, viewport);
    let texts_m = collect_texts_from_output(&out_m.shapes);
    assert_eq!(app.state_value("section_filter"), Some("spacemint"));
    assert!(texts_m
        .iter()
        .any(|(t, _)| t.to_ascii_uppercase().contains("OPERATING SYSTEM ROADMAP // LINUX SPACE-MINT")));
    assert!(!texts_m
        .iter()
        .any(|(t, _)| t.to_ascii_uppercase().contains("VISUAL + CODE STUDIO // SPACEIDE")));

    // 5. Click `"Focus: Spec & Fonts"` -> filters to Grammar & Fonts section!
    let btn_spec = texts_m
        .iter()
        .find(|(t, _)| t.trim() == "Focus: Spec & Fonts")
        .expect("Focus: Spec & Fonts button")
        .1;
    click_at(&ctx, &mut app, viewport, btn_spec.center());
    let out_s = render_steady(&ctx, &mut app, viewport);
    let texts_s = collect_texts_from_output(&out_s.shapes);
    assert_eq!(app.state_value("section_filter"), Some("spec"));
    assert!(texts_s
        .iter()
        .any(|(t, _)| t.contains("The 10 Canonical SML Fonts")));

    // 6. Test `"Reset Form"` button inside Row 9 form!
    app.set_state_value("listener_name", "Modified Studio Name");
    let btn_reset = texts_s
        .iter()
        .find(|(t, _)| t.trim() == "Reset Form")
        .expect("Reset Form button")
        .1;
    click_at(&ctx, &mut app, viewport, btn_reset.center());
    assert_eq!(app.state_value("listener_name"), Some("Michael & Anne"));

    // 7. Click `"Show Full Ecosystem"` -> restores `section_filter == "all"`!
    let out_after_reset = render_steady(&ctx, &mut app, viewport);
    let texts_ar = collect_texts_from_output(&out_after_reset.shapes);
    let btn_all = texts_ar
        .iter()
        .find(|(t, _)| t.trim() == "Show Full Ecosystem")
        .expect("Show Full Ecosystem button")
        .1;
    click_at(&ctx, &mut app, viewport, btn_all.center());
    assert_eq!(app.state_value("section_filter"), Some("all"));

    // 8. Click `"About & Credits"` -> opens modal dialog, then click `"Close Credits Window"`!
    let out_all = render_steady(&ctx, &mut app, viewport);
    let texts_all = collect_texts_from_output(&out_all.shapes);
    let btn_credits = texts_all
        .iter()
        .find(|(t, _)| t.trim() == "About & Credits")
        .expect("About & Credits button")
        .1;
    click_at(&ctx, &mut app, viewport, btn_credits.center());
    assert_eq!(app.state_value("credits_open"), Some("true"));
    let out_modal = render_steady(&ctx, &mut app, viewport);
    let texts_modal = collect_texts_from_output(&out_modal.shapes);
    let btn_close_credits = texts_modal
        .iter()
        .find(|(t, _)| t.trim() == "Close Credits Window")
        .expect("Close Credits Window button in modal")
        .1;
    click_at(&ctx, &mut app, viewport, btn_close_credits.center());
    assert_eq!(app.state_value("credits_open"), Some("false"));

    // 9. Click `"Open SML v0.9 Cheat Sheet"` -> resolves `reference.space` cleanly!
    let out_closed = render_steady(&ctx, &mut app, viewport);
    let texts_closed = collect_texts_from_output(&out_closed.shapes);
    let btn_cheat = texts_closed
        .iter()
        .find(|(t, _)| t.trim() == "Open SML v0.9 Cheat Sheet")
        .expect("Open SML v0.9 Cheat Sheet button")
        .1;
    click_at(&ctx, &mut app, viewport, btn_cheat.center());
    assert!(app.has_valid_ast());
    let out_ref = render_steady(&ctx, &mut app, viewport);
    let texts_ref = collect_texts_from_output(&out_ref.shapes);
    assert!(
        texts_ref
            .iter()
            .any(|(t, _)| t.contains("Cheat Sheet") || t.contains("SML")),
        "Expected SML v0.9 Cheat Sheet to render after clicking link!"
    );
}

#[test]
fn test_cosmic_menu_bar_and_restyle_studio_json_roundtrip() {
    use space_browser::chrome_style::BrowserChromeStyle;
    use std::path::PathBuf;

    let mut app = SpaceBrowserApp::default();
    let ctx = egui::Context::default();
    let viewport = Rect::from_min_size(Pos2::ZERO, Vec2::new(1460.0, 920.0));

    let mut last_out = None;
    for i in 0..3 {
        let raw_in = egui::RawInput {
            screen_rect: Some(viewport),
            time: Some(i as f64 * 0.016),
            ..Default::default()
        };
        last_out = Some(ctx.run(raw_in, |ctx| {
            app.render_ui(ctx, None);
        }));
    }
    let out = last_out.expect("rendered cosmic frame");
    let texts = collect_texts_from_output(&out.shapes);

    for expected_pill in [
        "☰ Menu",
        "🏠 Home",
        "📒 SpacePages",
        "📂 Open",
        "Go",
        "⬇ Downloads",
        "🗄 SQL",
        "⊞ IDE",
        "</> Studio",
        "🌌 Internet 2",
        "🎻 Conservatory",
        "🌐 Space-SML.com",
    ] {
        let found = texts
            .iter()
            .find(|(t, _)| t.trim() == expected_pill)
            .unwrap_or_else(|| {
                panic!(
                    "Expected cosmic menu pill '{}' to be visible! Rendered texts: {:?}",
                    expected_pill, texts
                )
            });
        assert!(
            found.1.right() <= 1460.0 && found.1.bottom() <= 110.0,
            "Cosmic menu pill '{}' overflowed top bar bounds: {:?}",
            expected_pill,
            found.1
        );
    }

    // Verify all built-in presets serialize & deserialize losslessly
    for preset in BrowserChromeStyle::all_presets() {
        let json = preset.to_json_pretty();
        let decoded = BrowserChromeStyle::from_json(&json)
            .unwrap_or_else(|e| panic!("Preset '{}' failed JSON roundtrip: {}", preset.preset_name, e));
        assert_eq!(decoded.preset_name, preset.preset_name);
        assert_eq!(decoded.cyan_neon, preset.cyan_neon);
        assert_eq!(decoded.go_fill, preset.go_fill);
    }

    // Push synthetic LoadChromeTheme dialog outcome & render Restyle Colour Studio open
    let mut custom_theme = BrowserChromeStyle::preset_rose_nebula();
    custom_theme.preset_name = "Custom Nebula Test".to_string();
    custom_theme.override_page_colours = true;
    app.dialog_queue
        .push_outcome(BrowserDialogOutcome::LoadChromeTheme(Ok((
            PathBuf::from("custom_nebula.json"),
            custom_theme.to_json_pretty(),
        ))));
    app.show_restyle_window = true;

    let mut out2 = None;
    for step in 0..3 {
        out2 = Some(ctx.run(
            egui::RawInput {
                screen_rect: Some(viewport),
                time: Some(0.1 + step as f64 * 0.016),
                ..Default::default()
            },
            |ctx| {
                app.render_ui(ctx, None);
            },
        ));
    }
    let out2 = out2.expect("restyle window frame");
    assert_eq!(app.chrome_style.preset_name, "Custom Nebula Test");
    let texts2 = collect_texts_from_output(&out2.shapes);
    assert!(
        texts2
            .iter()
            .any(|(t, _)| t.contains("Restyle & Edit Colours") || t.contains("Built-in Colour Presets")),
        "Expected Restyle & Edit Colours window to render! Texts: {:?}",
        texts2
    );
}

#[test]
fn test_favorites_manager_remove_pin_and_multi_browser_imports() {
    use space_browser::bookmarks_vault::{FavoritesStore, VaultTab};
    use std::path::PathBuf;

    let mut store = FavoritesStore::default();
    // Default pinned pills match the 3 cosmic strip buttons while keeping all 7 built-in portals in All Favorites
    let pinned_titles: Vec<String> = store.pinned_entries().map(|e| e.title.clone()).collect();
    assert_eq!(
        pinned_titles,
        vec!["🌌 Internet 2", "🎻 Conservatory", "🌐 Space-SML.com"]
    );
    assert_eq!(store.entries.len(), 7);

    // 1. Netscape HTML Bookmarks import (Safari / Chrome / Firefox / Edge export)
    let sample_html = r#"<!DOCTYPE NETSCAPE-Bookmark-file-1>
    <DL><p>
        <DT><H3>Audio &amp; DSP</H3>
        <DL><p>
            <DT><A HREF="https://rust-audio.discourse.group/">Rust Audio Guild</A>
            <DT><A HREF="https://xiph.org/flac/">FLAC Lossless Spec</A>
        </DL><p>
    </DL><p>"#;
    let (added_html, fmt_html) = store
        .import_bookmarks_from_str(sample_html, "Firefox")
        .expect("Netscape HTML import");
    assert_eq!(added_html, 2);
    assert!(fmt_html.contains("HTML"));
    assert!(store.is_favorited("https://xiph.org/flac/"));

    // 2. Chromium / Chrome / Brave / Edge `Bookmarks` JSON import
    let sample_chrome_json = r#"{
        "checksum": "abc",
        "roots": {
            "bookmark_bar": {
                "children": [
                    { "type": "url", "name": "WebGPU Spec", "url": "https://www.w3.org/TR/webgpu/" },
                    {
                        "type": "folder",
                        "name": "Studios",
                        "children": [
                            { "type": "url", "name": "Abbey Road", "url": "https://www.abbeyroad.com/" }
                        ]
                    }
                ]
            },
            "other": { "children": [] }
        },
        "version": 1
    }"#;
    let (added_chr, _) = store
        .import_bookmarks_from_str(sample_chrome_json, "Chrome")
        .expect("Chrome JSON import");
    assert_eq!(added_chr, 2);
    assert!(store.is_favorited("https://www.abbeyroad.com/"));

    // 3. Apple Safari `Bookmarks.plist` XML import
    let sample_safari_xml = r#"<?xml version="1.0" encoding="UTF-8"?>
    <plist version="1.0">
    <dict>
        <key>Children</key>
        <array>
            <dict>
                <key>URIDictionary</key>
                <dict>
                    <key>title</key>
                    <string>Apple Developer Metal</string>
                </dict>
                <key>URLString</key>
                <string>https://developer.apple.com/metal/</string>
                <key>WebBookmarkType</key>
                <string>WebBookmarkTypeLeaf</string>
            </dict>
        </array>
    </dict>
    </plist>"#;
    let (added_saf, _) = store
        .import_bookmarks_from_str(sample_safari_xml, "Safari")
        .expect("Safari Plist import");
    assert_eq!(added_saf, 1);
    assert!(store.is_favorited("https://developer.apple.com/metal/"));

    // 4. Pinning, individual removal, JSON roundtrip, and Clear Imported
    let json_saved = store.to_json();
    let mut reloaded = FavoritesStore::from_json(&json_saved).expect("Favorites JSON roundtrip");
    assert_eq!(reloaded.entries.len(), 12);
    assert!(reloaded.remove_by_url("https://www.w3.org/TR/webgpu/"));
    assert!(!reloaded.is_favorited("https://www.w3.org/TR/webgpu/"));
    let cleared = reloaded.remove_imported();
    assert_eq!(cleared, 4);
    assert_eq!(reloaded.entries.len(), 7);

    // 5. Render All Favorites Manager window inside SpaceBrowserApp
    let mut app = SpaceBrowserApp::default();
    app.dialog_queue
        .push_outcome(BrowserDialogOutcome::ImportBookmarksFile(Ok((
            PathBuf::from("bookmarks.html"),
            sample_html.to_string(),
        ))));
    app.vault_ui.open = true;
    app.vault_ui.active_tab = VaultTab::Favorites;

    let ctx = egui::Context::default();
    let viewport = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 800.0));
    for i in 0..2 {
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(viewport),
                time: Some(i as f64 * 0.016),
                ..Default::default()
            },
            |ctx| app.render_ui(ctx, None),
        );
    }
    assert!(app.favorites.is_favorited("https://rust-audio.discourse.group/"));
}

#[test]
fn test_passwords_manager_encrypted_vault_and_multi_manager_imports() {
    use space_browser::bookmarks_vault::{
        autofill_sml_state, generate_strong_password, PasswordVault, VaultTab,
    };
    use std::collections::HashMap;
    use std::path::PathBuf;

    let mut vault = PasswordVault::default();

    // 1. Chrome / Brave / Edge CSV
    let chrome_csv = "name,url,username,password,note\nGitHub,https://github.com/login,anne@saxon.studio,\"S3cr3t,With,Commas!\",Main dev\n";
    let (a1, _, fmt1) = vault.import_passwords_from_str(chrome_csv).unwrap();
    assert_eq!(a1, 1);
    assert!(fmt1.contains("Chrome"));

    // 2. Safari / Apple Passwords CSV
    let safari_csv = "Title,URL,Username,Password,Notes,OTPAuth\nBandcamp,https://bandcamp.com/login,michael@saxon.studio,GoldVinyl99!,Artist account,\n";
    let (a2, _, fmt2) = vault.import_passwords_from_str(safari_csv).unwrap();
    assert_eq!(a2, 1);
    assert!(fmt2.contains("Safari"));

    // 3. Firefox CSV
    let firefox_csv = "url,username,password,httpRealm,formActionOrigin,guid,timeCreated,timeLastUsed,timePasswordChanged\nhttps://crates.io/,cargo_author,Rustacean#2026,,https://crates.io/,{1},1,1,1\n";
    let (a3, _, fmt3) = vault.import_passwords_from_str(firefox_csv).unwrap();
    assert_eq!(a3, 1);
    assert!(fmt3.contains("Firefox"));

    // 4. Bitwarden CSV & Bitwarden JSON
    let bitwarden_csv = "folder,favorite,type,name,notes,fields,reprompt,login_uri,login_username,login_password,login_totp\nStudio,1,login,SpaceCloud,Vault note,,0,https://cloud.space-sml.com,commander,WarpDrive!42,\n";
    let (a4, _, fmt4) = vault.import_passwords_from_str(bitwarden_csv).unwrap();
    assert_eq!(a4, 1);
    assert!(fmt4.contains("Bitwarden CSV"));

    let bitwarden_json = r#"{
        "encrypted": false,
        "items": [
            {
                "name": "ProtonMail",
                "notes": "Encrypted mail",
                "login": {
                    "username": "anne@proton.me",
                    "password": "QuantumKey$88",
                    "uris": [{ "uri": "https://mail.proton.me/" }]
                }
            }
        ]
    }"#;
    let (a5, _, fmt5) = vault.import_passwords_from_str(bitwarden_json).unwrap();
    assert_eq!(a5, 1);
    assert_eq!(fmt5, "Bitwarden JSON");

    // 5. 1Password CSV
    let onepass_csv = "Title,Website,Username,Password,Notes\nSoundCloud,https://soundcloud.com,saxon_duo,ProgRock77,Stems\n";
    let (a6, _, fmt6) = vault.import_passwords_from_str(onepass_csv).unwrap();
    assert_eq!(a6, 1);
    assert!(fmt6.contains("1Password"));
    assert_eq!(vault.entries.len(), 6);
    assert_eq!(
        vault
            .find_for_url("https://github.com/login")
            .map(|e| e.password.as_str()),
        Some("S3cr3t,With,Commas!")
    );

    // 6. Master Password encryption + wrong-password rejection + unlock roundtrip
    vault.set_master_password(Some("CosmicMaster#2026".to_string()));
    let encrypted_blob = vault.to_encrypted_blob();
    assert!(!String::from_utf8_lossy(&encrypted_blob).contains("S3cr3t,With,Commas!"));

    let mut locked_vault = PasswordVault::from_encrypted_blob(encrypted_blob);
    assert!(locked_vault.is_locked());
    assert!(locked_vault
        .unlock_with_master_password("WrongPass")
        .is_err());
    let unlocked_count = locked_vault
        .unlock_with_master_password("CosmicMaster#2026")
        .expect("correct master password unlocks vault");
    assert_eq!(unlocked_count, 6);
    assert!(!locked_vault.is_locked());

    // 7. Strong password generator & SML @state autofill
    let gen_pw = generate_strong_password(24);
    assert_eq!(gen_pw.len(), 24);
    let mut state = HashMap::new();
    state.insert("username".to_string(), String::new());
    state.insert("password".to_string(), String::new());
    autofill_sml_state(&mut state, "anne@saxon.studio", "OrbitPass!");
    assert_eq!(state.get("username").map(|s| s.as_str()), Some("anne@saxon.studio"));
    assert_eq!(state.get("password").map(|s| s.as_str()), Some("OrbitPass!"));

    // 8. Render Passwords Manager tab inside SpaceBrowserApp
    let mut app = SpaceBrowserApp::default();
    app.dialog_queue
        .push_outcome(BrowserDialogOutcome::ImportPasswordsFile(Ok((
            PathBuf::from("safari_passwords.csv"),
            safari_csv.to_string(),
        ))));
    app.vault_ui.open = true;
    app.vault_ui.active_tab = VaultTab::Passwords;

    let ctx = egui::Context::default();
    let viewport = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 800.0));
    for i in 0..2 {
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(viewport),
                time: Some(i as f64 * 0.016),
                ..Default::default()
            },
            |ctx| app.render_ui(ctx, None),
        );
    }
    assert_eq!(app.passwords.entries.len(), 1);
    assert_eq!(app.passwords.entries[0].username, "michael@saxon.studio");
}

fn count_header_circles_and_custom_textures(
    shapes: &[egui::epaint::ClippedShape],
    max_y: f32,
) -> (usize, usize) {
    fn walk(
        shape: &egui::epaint::Shape,
        max_y: f32,
        circles: &mut usize,
        textured_meshes: &mut usize,
    ) {
        match shape {
            egui::epaint::Shape::Circle(c) => {
                if c.center.y <= max_y {
                    *circles += 1;
                }
            }
            egui::epaint::Shape::Mesh(m) => {
                if m.texture_id != egui::TextureId::default()
                    && m.vertices.iter().any(|v| v.pos.y <= max_y)
                {
                    *textured_meshes += 1;
                }
            }
            egui::epaint::Shape::Vec(v) => {
                for s in v {
                    walk(s, max_y, circles, textured_meshes);
                }
            }
            _ => {}
        }
    }
    let mut circles = 0usize;
    let mut textured = 0usize;
    for cs in shapes {
        walk(&cs.shape, max_y, &mut circles, &mut textured);
    }
    (circles, textured)
}

#[test]
fn test_menu_starfield_off_and_custom_header_picture_backdrop() {
    use space_browser::chrome_style::BrowserChromeStyle;
    use std::path::PathBuf;
    use std::time::{Duration, Instant};

    let mut app = SpaceBrowserApp::default();
    // Ensure deterministic default Internet 2 Cosmic preset (`media/Space.jpeg` banner, starfield OFF)
    app.chrome_style = BrowserChromeStyle::default();
    assert!(
        !app.chrome_style.show_starfield && !app.chrome_style.show_nebula,
        "Default BrowserChromeStyle must have starfield & nebula OFF!"
    );
    assert_eq!(
        app.chrome_style.header_bg_image_path.as_deref(),
        Some("media/Space.jpeg"),
        "Default BrowserChromeStyle must use media/Space.jpeg as the main banner!"
    );

    let ctx = egui::Context::default();
    let viewport = Rect::from_min_size(Pos2::ZERO, Vec2::new(1360.0, 860.0));

    // 1. Default `media/Space.jpeg` banner -> zero starfield circles AND paints the GPU banner texture
    //    both on `home.space` AND when navigating to an `https://` website!
    let start_def = Instant::now();
    let mut space_banner_painted = false;
    while start_def.elapsed() < Duration::from_secs(3) {
        let out_def = ctx.run(
            egui::RawInput {
                screen_rect: Some(viewport),
                time: Some(start_def.elapsed().as_secs_f64()),
                ..Default::default()
            },
            |ctx| app.render_ui(ctx, None),
        );
        let (def_circles, def_tex) =
            count_header_circles_and_custom_textures(&out_def.shapes, 82.0);
        if def_tex >= 1 {
            assert_eq!(
                def_circles, 0,
                "Default Space.jpeg banner must have zero starfield circles, got {}",
                def_circles
            );
            space_banner_painted = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(15));
    }
    assert!(
        space_banner_painted,
        "Expected media/Space.jpeg GPU texture mesh to render as the default top banner!"
    );

    // Verify `media/Space.jpeg` STILL renders locally even when browsing an `https://` URL!
    app.navigate_to("https://example.com");
    let out_https = render_steady(&ctx, &mut app, viewport);
    let (https_circles, https_tex) =
        count_header_circles_and_custom_textures(&out_https.shapes, 82.0);
    assert_eq!(https_circles, 0);
    assert!(
        https_tex >= 1,
        "Default media/Space.jpeg banner must stay loaded locally even when browsing https:// URLs!"
    );
    app.navigate_to("space://home.space");

    // 2. Explicitly clear custom picture & enable starfield -> renders starlight circles in header (`y <= 82.0`)
    app.chrome_style.header_bg_image_path = None;
    app.chrome_style.show_starfield = true;
    app.chrome_style.show_nebula = true;
    let out_stars = render_steady(&ctx, &mut app, viewport);
    let (stars_on_circles, stars_on_tex) =
        count_header_circles_and_custom_textures(&out_stars.shapes, 82.0);
    assert!(
        stars_on_circles >= 20,
        "Expected cosmic starfield circles in header when explicitly enabled without image, got {}",
        stars_on_circles
    );
    assert_eq!(stars_on_tex, 0);

    // 3. Turn Starfield & Nebula OFF -> zero starlight circles in header!
    app.chrome_style.show_starfield = false;
    app.chrome_style.show_nebula = false;
    let out_off = render_steady(&ctx, &mut app, viewport);
    let (stars_off_circles, stars_off_tex) =
        count_header_circles_and_custom_textures(&out_off.shapes, 82.0);
    assert_eq!(
        stars_off_circles, 0,
        "Expected zero starfield circles in header when starfield is turned off, got {}",
        stars_off_circles
    );
    assert_eq!(stars_off_tex, 0);

    // 4. Replace menu bar backdrop with another custom picture (`media/internet2_hero.jpg`)
    let hero_img = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("media/internet2_hero.jpg");
    assert!(hero_img.exists(), "Bundled test image missing: {:?}", hero_img);

    app.chrome_style.show_starfield = true;
    app.chrome_style.show_nebula = true;
    app.dialog_queue
        .push_outcome(BrowserDialogOutcome::PickHeaderBgImage(hero_img.clone()));

    let start = Instant::now();
    let mut custom_tex_painted = false;
    while start.elapsed() < Duration::from_secs(3) {
        let out_pic = ctx.run(
            egui::RawInput {
                screen_rect: Some(viewport),
                time: Some(start.elapsed().as_secs_f64()),
                ..Default::default()
            },
            |ctx| app.render_ui(ctx, None),
        );
        let (pic_circles, pic_tex) =
            count_header_circles_and_custom_textures(&out_pic.shapes, 82.0);
        if pic_tex >= 1 {
            assert_eq!(
                pic_circles, 0,
                "Starfield circles should be off when custom header picture is active"
            );
            custom_tex_painted = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(15));
    }
    assert!(
        custom_tex_painted,
        "Expected custom picture GPU texture mesh to render across the top menu bar!"
    );
    assert!(!app.chrome_style.show_starfield);
    assert!(!app.chrome_style.show_nebula);
    assert_eq!(
        app.chrome_style.header_bg_image_path.as_deref(),
        Some(hero_img.to_string_lossy().as_ref())
    );

    // 5. Verify JSON serialization/deserialization & legacy migration
    app.chrome_style.header_bg_image_dim = 0.42;
    app.chrome_style.apply_bg_image_to_navbar = true;
    let json = app.chrome_style.to_json_pretty();
    let roundtripped = BrowserChromeStyle::from_json(&json).expect("JSON roundtrip with custom bg");
    assert_eq!(
        roundtripped.header_bg_image_path,
        app.chrome_style.header_bg_image_path
    );
    assert!((roundtripped.header_bg_image_dim - 0.42).abs() < 0.001);
    assert!(roundtripped.apply_bg_image_to_navbar);
}

#[test]
fn test_home_page_top_buttons_move_down_to_sections() {
    let find_text_rect = |shapes: &[egui::epaint::ClippedShape], needle: &str| -> Option<Rect> {
        let low = needle.to_ascii_lowercase();
        collect_texts_from_output(shapes)
            .into_iter()
            .find(|(t, _)| t.to_ascii_lowercase().contains(&low))
            .map(|(_, r)| r)
    };

    // Part A: Laptop viewport (1280x840) — test the very first top navbar buttons (`All Showcase`,
    // `1080p Cinema`, `Stardust Split-Lab`, `Why Space Code`) right at the top of the Home Page!
    {
        let mut app = SpaceBrowserApp::default();
        let ctx = egui::Context::default();
        let laptop_vp = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 840.0));

        for (nav_label, expected_mode, expected_section_title) in [
            (
                "All Showcase",
                "all",
                "Galaxy Rotating & Text Disintegrating",
            ),
            (
                "1080p Cinema",
                "cinema",
                "Galaxy Rotating & Text Disintegrating",
            ),
            ("Stardust Split-Lab", "lab", "Interactive GPU Texture Lab"),
            (
                "Why Space Code",
                "code",
                "Zero-JavaScript Reactive @state Control Deck",
            ),
        ] {
            app.navigate_to("#top");
            let out_top = render_steady(&ctx, &mut app, laptop_vp);
            let nav_rect = find_text_rect(&out_top.shapes, nav_label).unwrap_or_else(|| {
                panic!(
                    "Expected top navbar button {:?} at top of Home Page! Visible texts: {:?}",
                    nav_label,
                    collect_texts_from_output(&out_top.shapes)
                )
            });
            click_at(&ctx, &mut app, laptop_vp, nav_rect.center());
            let out_after = render_steady(&ctx, &mut app, laptop_vp);
            assert_eq!(app.state_value("view_mode"), Some(expected_mode));
            let target_rect =
                find_text_rect(&out_after.shapes, expected_section_title).unwrap_or_else(|| {
                    panic!(
                        "After clicking navbar {:?}, expected {:?} to scroll into view! Texts: {:?}",
                        nav_label,
                        expected_section_title,
                        collect_texts_from_output(&out_after.shapes)
                    )
                });
            assert!(
                target_rect.top() > 75.0 && target_rect.top() < 260.0,
                "Navbar {:?} must move down so {:?} sits near the top of CentralPanel! Got top={}",
                nav_label,
                expected_section_title,
                target_rect.top()
            );
        }
    }

    // Part B: Desktop viewport (1280x1260) — test all 5 Hero showcase buttons
    // (`🌌 Full Home Showcase`, `🎬 1080p Cinema Stage`, `✨ Stardust Split-Slider`,
    // `⚡ Space Code vs. HTML`, `🗔 Engine Architecture`)!
    {
        let mut app = SpaceBrowserApp::default();
        let ctx = egui::Context::default();
        let desktop_vp = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 1260.0));

        let out_init = render_steady(&ctx, &mut app, desktop_vp);
        let init_row2_top = find_text_rect(&out_init.shapes, "Galaxy Rotating & Text Disintegrating")
            .map(|r| r.top())
            .unwrap_or(9999.0);
        assert!(
            init_row2_top > 450.0,
            "Expected Row 2 video title to start well down the viewport before clicking showcase button, got y={}",
            init_row2_top
        );

        for (btn_label, expected_mode, expected_section_title) in [
            (
                "Full Home Showcase",
                "all",
                "Galaxy Rotating & Text Disintegrating",
            ),
            (
                "1080p Cinema Stage",
                "cinema",
                "Galaxy Rotating & Text Disintegrating",
            ),
            (
                "Stardust Split-Slider",
                "lab",
                "Interactive GPU Texture Lab",
            ),
            (
                "Space Code vs. HTML",
                "code",
                "Zero-JavaScript Reactive @state Control Deck",
            ),
        ] {
            app.navigate_to("#top");
            let out_top = render_steady(&ctx, &mut app, desktop_vp);
            let btn_rect = find_text_rect(&out_top.shapes, btn_label).unwrap_or_else(|| {
                panic!(
                    "Expected Hero button {:?} to be visible! Texts: {:?}",
                    btn_label,
                    collect_texts_from_output(&out_top.shapes)
                )
            });
            click_at(&ctx, &mut app, desktop_vp, btn_rect.center());
            let out_after = render_steady(&ctx, &mut app, desktop_vp);
            assert_eq!(app.state_value("view_mode"), Some(expected_mode));
            let target_rect =
                find_text_rect(&out_after.shapes, expected_section_title).unwrap_or_else(|| {
                    panic!(
                        "After clicking Hero button {:?}, expected {:?} to scroll into view! Texts: {:?}",
                        btn_label,
                        expected_section_title,
                        collect_texts_from_output(&out_after.shapes)
                    )
                });
            assert!(
                target_rect.top() > 75.0
                    && target_rect.top() < 520.0
                    && target_rect.top() < init_row2_top - 500.0,
                "Hero button {:?} must move down so {:?} rises prominently into the viewport! Got top={} (was {})",
                btn_label,
                expected_section_title,
                target_rect.top(),
                init_row2_top
            );
        }

        // Verify `🗔 Engine Architecture` modal button opens and closes cleanly
        app.navigate_to("#top");
        let out_top = render_steady(&ctx, &mut app, desktop_vp);
        let btn_arch = find_text_rect(&out_top.shapes, "Engine Architecture")
            .expect("Hero button '🗔 Engine Architecture'");
        click_at(&ctx, &mut app, desktop_vp, btn_arch.center());
        assert_eq!(app.state_value("spec_modal"), Some("true"));
        let out_modal = render_steady(&ctx, &mut app, desktop_vp);
        let btn_close = find_text_rect(&out_modal.shapes, "Close Architecture Brief")
            .expect("Modal close button 'Close Architecture Brief'");
        click_at(&ctx, &mut app, desktop_vp, btn_close.center());
        assert_eq!(app.state_value("spec_modal"), Some("false"));
    }
}

#[test]
fn test_html_webview_placement_menu_occlusion_and_url_pill_sizing() {
    use space_browser::chrome_style::BrowserChromeStyle;

    let mut app = SpaceBrowserApp::default();
    app.chrome_style = BrowserChromeStyle::preset_daylight_studio();
    let ctx = egui::Context::default();
    let viewport = Rect::from_min_size(Pos2::ZERO, Vec2::new(1460.0, 900.0));

    // 1. Verify URL Pill Box sizing, larger readable text, generous padding from all edges,
    //    and single clean capsule border on Light & Dark themes!
    let out_home = render_steady(&ctx, &mut app, viewport);
    let home_texts = collect_texts_from_output(&out_home.shapes);
    let url_text_rect = home_texts
        .iter()
        .find(|(t, r)| r.top() < 55.0 && t.contains("space://home.space"))
        .expect("URL bar text 'space://home.space' must render in Row 1")
        .1;

    let mut row1_pills = Vec::new();
    for cs in &out_home.shapes {
        collect_rounded_rects(&cs.shape, &mut row1_pills);
    }
    let matching_url_capsules: Vec<Rect> = row1_pills
        .iter()
        .filter_map(|(r, _, _)| {
            if r.top() < 50.0
                && r.left() > 50.0
                && r.width() > 300.0
                && r.width() < 1200.0
                && r.left() <= url_text_rect.left()
                && r.right() >= url_text_rect.right()
            {
                Some(*r)
            } else {
                None
            }
        })
        .collect();
    assert_eq!(
        matching_url_capsules.len(),
        1,
        "Light theme URL pill should draw a single clean capsule border (no double concentric halo!), got: {:?}",
        matching_url_capsules
    );
    let pill_rect = matching_url_capsules[0];
    assert!(
        pill_rect.height() >= 30.0,
        "URL pill box must be tall and comfortable (>= 30px), got height={} ({:?})",
        pill_rect.height(),
        pill_rect
    );
    assert!(
        pill_rect.width() >= 480.0,
        "URL pill box must be wide (>= 480px on 1460px viewport), got width={}",
        pill_rect.width()
    );
    assert!(
        url_text_rect.height() >= 14.0,
        "URL text inside pill must use larger readable font (>= 14px ink box), got height={}",
        url_text_rect.height()
    );
    let left_pad = url_text_rect.left() - pill_rect.left();
    let top_pad = url_text_rect.top() - pill_rect.top();
    let bottom_pad = pill_rect.bottom() - url_text_rect.bottom();
    assert!(
        left_pad >= 14.0 && top_pad >= 5.0 && bottom_pad >= 5.0,
        "URL text must have generous breathing room from pill edges! left_pad={}, top_pad={}, bottom_pad={} (pill={:?}, text={:?})",
        left_pad,
        top_pad,
        bottom_pad,
        pill_rect,
        url_text_rect
    );

    // 2. Navigate to an HTML page (`https://google.com`) and verify exact CentralPanel WebView placement:
    //    - Strictly below Row 2 of the top menu bar (zero overlap on Row 2!)
    //    - Strictly above the bottom audio dock (zero gap above bottom dock!)
    //    - Edge-to-edge horizontally (`min.x == 0.0`, `width == 1460.0`)
    //    - Platform-accurate bottom-left `NSView` y-coordinate on macOS!
    app.navigate_to("https://google.com");
    assert!(app.is_web_url_mode());
    let out_web = render_steady(&ctx, &mut app, viewport);
    let web_texts = collect_texts_from_output(&out_web.shapes);
    let row2_fav_rect = web_texts
        .iter()
        .find(|(t, r)| r.top() < 100.0 && t.contains("Conservatory"))
        .expect("Row 2 pinned favorite pill must remain visible")
        .1;

    let central_rect = app
        .last_webview_central_rect()
        .expect("WebView central_rect must be recorded in web_url_mode");
    assert!(
        (central_rect.left() - 0.0).abs() < 0.5 && (central_rect.width() - 1460.0).abs() < 0.5,
        "HTML WebView must span edge-to-edge horizontally with zero side margins, got {:?}",
        central_rect
    );
    assert!(
        central_rect.top() >= row2_fav_rect.bottom() + 4.0,
        "HTML WebView top ({}) must sit strictly below Row 2 pills (bottom={})!",
        central_rect.top(),
        row2_fav_rect.bottom()
    );
    assert!(
        central_rect.bottom() >= 855.0 && central_rect.bottom() <= 876.0,
        "HTML WebView bottom ({}) must meet the top of the bottom audio dock cleanly!",
        central_rect.bottom()
    );

    let (bx, by, bw, bh) = SpaceBrowserApp::compute_webview_logical_rect(viewport, central_rect);
    assert!((bx - 0.0).abs() < 0.5);
    assert!((bw - 1460.0).abs() < 0.5);
    assert!((bh - central_rect.height() as f64).abs() < 0.5);
    #[cfg(target_os = "macos")]
    {
        let expected_macos_bottom_y = (viewport.height() - central_rect.max.y) as f64;
        assert!(
            (by - expected_macos_bottom_y).abs() < 0.5 && by < 45.0,
            "On macOS NSView (bottom-left origin), WebView y ({}) must equal dock height ({}) — NOT top header y!",
            by,
            expected_macos_bottom_y
        );
    }
    assert!(!app.is_webview_paused_for_overlay());

    // 3. Click `☰ Menu` while HTML WebView is active -> dropdown opens AND WebView immediately pauses/hides
    //    so it NEVER covers the dropdown menu!
    let menu_btn_rect = web_texts
        .iter()
        .find(|(t, r)| r.top() < 55.0 && t.contains("☰ Menu"))
        .expect("☰ Menu button in Row 1")
        .1;
    click_at(&ctx, &mut app, viewport, menu_btn_rect.center());
    let out_menu_open = render_steady(&ctx, &mut app, viewport);
    let menu_texts = collect_texts_from_output(&out_menu_open.shapes);
    assert!(
        menu_texts
            .iter()
            .any(|(t, _)| t.contains("All Favorites & Import")),
        "Expected ☰ Menu dropdown items to render when clicked! Texts: {:?}",
        menu_texts
    );
    assert!(
        app.is_webview_paused_for_overlay(),
        "Native WebView MUST be hidden/paused whenever ☰ Menu dropdown is open so it never covers the menu!"
    );
    assert!(
        menu_texts
            .iter()
            .any(|(t, _)| t.contains("WebView paused behind open SpaceBrowser menu")),
        "Expected CentralPanel paused indicator while ☰ Menu is open!"
    );

    // Clicking outside / Escape closes the menu and immediately unpauses the WebView!
    let _ = ctx.run(
        egui::RawInput {
            screen_rect: Some(viewport),
            events: vec![egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
            ..Default::default()
        },
        |ctx| app.render_ui(ctx, None),
    );
    let _ = render_steady(&ctx, &mut app, viewport);
    assert!(
        !app.is_webview_paused_for_overlay(),
        "Closing ☰ Menu must restore WebView visibility!"
    );
}

#[test]
fn test_html_conversion_and_bookmark_title_not_home_space() {
    let tmp_html = std::env::temp_dir().join("space_browser_test_zen_convert.html");
    let html_body = r#"<!DOCTYPE html>
<html>
<head>
    <title>Lotus Zen Observatory — Botanical Showcase</title>
</head>
<body>
    <h1>The Road to Spatial Enlightenment</h1>
    <p>Littering a dark and dreary road lay the past relics of browser-specific tags.</p>
</body>
</html>"#;
    std::fs::write(&tmp_html, html_body).expect("write temporary html file");

    let mut app = SpaceBrowserApp::default();
    let ctx = egui::Context::default();
    let viewport = Rect::from_min_size(Pos2::ZERO, Vec2::new(1360.0, 860.0));

    // Navigate to the HTML page -> enters `web_url_mode`
    app.navigate_to(&tmp_html.to_string_lossy());
    assert!(app.is_web_url_mode());

    // 1. Verify bookmarking/current_page_title uses the HTML <title>, NEVER `home.space`!
    assert_eq!(
        app.current_page_title(),
        "Lotus Zen Observatory — Botanical Showcase"
    );

    // Also verify URL fallback when viewing a remote HTML URL before fetch finishes:
    let mut remote_app = SpaceBrowserApp::default();
    remote_app.navigate_to("https://csszengarden.com/214/");
    let fallback_title = remote_app.current_page_title();
    assert!(
        fallback_title.contains("csszengarden.com"),
        "Expected clean domain title for HTML bookmark, NEVER home.space! Got: {}",
        fallback_title
    );
    assert!(!fallback_title.contains("Where Only Space Is The Limit"));

    // 2. Open `☰ Menu` so WebView pauses (`is_webview_paused_for_overlay() == true`), then convert!
    let out_web = render_steady(&ctx, &mut app, viewport);
    let menu_btn = collect_texts_from_output(&out_web.shapes)
        .into_iter()
        .find(|(t, r)| r.top() < 55.0 && t.contains("☰ Menu"))
        .expect("☰ Menu button")
        .1;
    click_at(&ctx, &mut app, viewport, menu_btn.center());
    let _ = render_steady(&ctx, &mut app, viewport);
    assert!(app.is_webview_paused_for_overlay());

    // Opening SpaceIDE while on an HTML page (even with menu open / WebView paused) MUST convert the HTML page!
    app.open_builtin_ide();
    assert!(
        app.embedded_ide
            .raw_sml
            .contains("Lotus Zen Observatory")
            && app.embedded_ide
                .raw_sml
                .contains("The Road to Spatial Enlightenment"),
        "SpaceIDE must load converted HTML page instead of home.space! Got:\n{}",
        &app.embedded_ide.raw_sml[..app.embedded_ide.raw_sml.len().min(400)]
    );

    // And converting directly inside SpaceBrowser (`convert_active_html_to_space_in_browser`) also converts the HTML page!
    let mut app2 = SpaceBrowserApp::default();
    app2.navigate_to(&tmp_html.to_string_lossy());
    assert!(app2.convert_active_html_to_space_in_browser());
    assert!(!app2.is_web_url_mode());
    let out_converted = render_steady(&ctx, &mut app2, viewport);
    let converted_texts = collect_texts_from_output(&out_converted.shapes);
    assert!(
        converted_texts
            .iter()
            .any(|(t, _)| t.contains("The Road to Spatial Enlightenment")),
        "Converted HTML page must render in SpaceBrowser! Texts: {:?}",
        converted_texts
    );

    let _ = std::fs::remove_file(&tmp_html);
}

#[test]
fn test_retina_percent_zoom_scale_without_font_atlas_crash_or_overflow() {
    let mut app = SpaceBrowserApp::default();
    let ctx = egui::Context::default();
    // Simulate macOS Retina 2x HiDPI display where epaint FontAtlas previously overflowed!
    ctx.set_pixels_per_point(2.0);
    let viewport = Rect::from_min_size(Pos2::ZERO, Vec2::new(1360.0, 860.0));

    let out_100 = render_steady(&ctx, &mut app, viewport);
    let h_100 = collect_texts_from_output(&out_100.shapes)
        .into_iter()
        .find(|(t, r)| r.top() > 85.0 && r.bottom() < 780.0 && t.contains("Where Only Space Is The Limit"))
        .expect("Page headline at 100% zoom")
        .1
        .height();

    for z in [0.70_f32, 0.80, 0.90, 1.00, 1.15, 1.30, 1.45, 1.60, 1.25, 0.85, 1.00] {
        app.set_zoom(&ctx, z);
        let out_z = render_steady(&ctx, &mut app, viewport);
        let texts_z = collect_texts_from_output(&out_z.shapes);
        for (txt, rect) in &texts_z {
            assert!(
                rect.right() <= viewport.right() + 2.0,
                "Zoom {:.0}% caused right-edge text overflow for {:?}: rect={:?} viewport={:?}",
                z * 100.0,
                txt,
                rect,
                viewport
            );
        }
        if (z - 1.45).abs() < 0.01 {
            let h_145 = texts_z
                .into_iter()
                .find(|(t, r)| r.top() > 85.0 && r.bottom() < 780.0 && t.contains("Where Only Space Is The Limit"))
                .expect("Page headline at 145% zoom")
                .1
                .height();
            assert!(
                h_145 > h_100 * 1.18,
                "Expected 145% zoom headline height ({}) to scale noticeably larger than 100% ({})!",
                h_145,
                h_100
            );
        }
    }
    assert!((app.zoom_level() - 1.0).abs() < 0.01);
}

#[test]
fn test_editing_tools_dropdown_replaces_font_theme_in_row1() {
    let mut app = SpaceBrowserApp::default();
    let ctx = egui::Context::default();
    let viewport = Rect::from_min_size(Pos2::ZERO, Vec2::new(1360.0, 860.0));

    let out = render_steady(&ctx, &mut app, viewport);
    let top_texts = collect_texts_from_output(&out.shapes);

    // Row 1 must show `🛠 Editing Tools` instead of top-level `🔤 Font: @theme`
    assert!(
        !top_texts
            .iter()
            .any(|(t, r)| r.top() < 50.0 && t.contains("Font: @theme")),
        "Top-level 'Font: @theme' should now be inside 'Editing Tools' dropdown!"
    );
    let tools_rect = top_texts
        .iter()
        .find(|(t, r)| r.top() < 50.0 && t.contains("Editing Tools"))
        .expect("Expected '🛠 Editing Tools' menu button in Row 1")
        .1;

    // Click `🛠 Editing Tools` and verify all requested entries appear inside the dropdown!
    click_at(&ctx, &mut app, viewport, tools_rect.center());
    let out_open = render_steady(&ctx, &mut app, viewport);
    let menu_texts = collect_texts_from_output(&out_open.shapes);

    for expected_entry in [
        "Font: @theme",
        "Print",
        "Select All",
        "Spellchecker",
        "Emoji & Symbols",
        "Find",
        "History",
        "Zen Picture Studio",
        "Help",
    ] {
        assert!(
            menu_texts.iter().any(|(t, _)| t.contains(expected_entry)),
            "Expected {:?} inside '🛠 Editing Tools' dropdown! Visible texts: {:?}",
            expected_entry,
            menu_texts
        );
    }
}

#[test]
fn test_image_cache_downscale_full_resolution_and_frequent_hit_pruning() {
    use space_browser::image_cache::{
        load_or_recode_local_image_with_mode, prune_media_cache_keep_frequent, record_cache_hit,
        temp_media_cache_dir, OPTIMIZED_MAX_DIMENSION_PX,
    };

    let tmp_src = std::env::temp_dir().join("space_test_hi_res_2400x1600.png");
    let mut rgb = vec![0u8; 2400 * 1600 * 4];
    for (i, chunk) in rgb.chunks_exact_mut(4).enumerate() {
        chunk[0] = (i % 251) as u8;
        chunk[1] = ((i / 7) % 251) as u8;
        chunk[2] = 180;
        chunk[3] = 255;
    }
    image::save_buffer_with_format(
        &tmp_src,
        &rgb,
        2400,
        1600,
        image::ColorType::Rgba8,
        image::ImageFormat::Png,
    )
    .expect("write 2400x1600 PNG");

    // 1. Default optimized cache mode (`full_res = false`) downscales to `<= 1280px`!
    let opt = load_or_recode_local_image_with_mode(&tmp_src, false).expect("optimized load");
    assert!(
        opt.width <= OPTIMIZED_MAX_DIMENSION_PX as usize
            && opt.height <= OPTIMIZED_MAX_DIMENSION_PX as usize,
        "Default cache mode must downscale 2400x1600 image to <= {}px, got {}x{}",
        OPTIMIZED_MAX_DIMENSION_PX,
        opt.width,
        opt.height
    );
    assert_eq!(opt.width, 1280);

    // 2. Full resolution mode (`full_res = true`) preserves full 2400x1600 resolution!
    let full = load_or_recode_local_image_with_mode(&tmp_src, true).expect("full_res load");
    assert_eq!((full.width, full.height), (2400, 1600));

    // 3. Verify frequency-aware pruning keeps frequently used cache files while evicting one-off files!
    let cache_dir = temp_media_cache_dir();
    let _ = std::fs::create_dir_all(&cache_dir);
    let frequent_file = cache_dir.join("test_freq_keep_999.png");
    let single_use_file = cache_dir.join("test_single_evict_999.png");
    std::fs::write(&frequent_file, b"frequent_cached_png_payload").unwrap();
    std::fs::write(&single_use_file, vec![42u8; 300 * 1024]).unwrap();

    for _ in 0..10 {
        record_cache_hit(&frequent_file);
    }
    record_cache_hit(&single_use_file);

    // Prune down to `current_count - 1` so at least 1 low-score file must be evicted
    let current_png_count = std::fs::read_dir(&cache_dir)
        .unwrap()
        .flatten()
        .filter(|e| e.path().extension().and_then(|s| s.to_str()) == Some("png"))
        .count();
    if current_png_count >= 2 {
        let _ = prune_media_cache_keep_frequent(current_png_count - 1, u64::MAX);
        assert!(
            frequent_file.exists(),
            "Frequently-hit cached image MUST be preserved during cache cleanup!"
        );
    }

    let _ = std::fs::remove_file(&tmp_src);
    let _ = std::fs::remove_file(&frequent_file);
    let _ = std::fs::remove_file(&single_use_file);
}

#[test]
fn test_ide_hold_middle_mouse_resize_full_resolution_and_help_menu() {
    let sml = r#"space "Hold Middle & Full Res Test" (version: "0.9.0", hide_title_banner: true) {
    grid (columns: 12, gap: 16px) {
        card "Centered Hero Box" (span: 12, position: "center", lock_middle: true, max_width: 520px, min_height: 120px) {
            "Drag my right or left edge with the mouse to resize max_width in px!"
        }
        image "Banner Pic" (span: 12, src: "media/Space.jpeg", width: 420px, height: 180px)
    }
}"#;

    let mut ws = SpaceIdeWorkspace::default();
    ws.load_sml_source(sml.to_string(), None);
    let ctx = egui::Context::default();
    space_browser::fonts::install_standard_fonts(&ctx);
    let viewport = Rect::from_min_size(Pos2::ZERO, Vec2::new(1480.0, 900.0));

    // Render steady to locate the Hold-Middle box (`520px` wide centered inside the canvas)
    let mut last_out = None;
    for step in 0..4 {
        last_out = Some(ctx.run(
            egui::RawInput {
                screen_rect: Some(viewport),
                time: Some(step as f64 * 0.05),
                ..Default::default()
            },
            |ctx| {
                let _ = ws.render_ui(ctx, false);
            },
        ));
    }
    let out = last_out.unwrap();
    let ide_texts = collect_texts_from_output(&out.shapes);

    // Verify IDE toolbar buttons (`↩ Undo`, `↪ Redo`, `🎨 Zen Pictures`, `🖼 Full Res`, `Insert`) are visible
    for expected_btn in ["↩ Undo", "↪ Redo", "Zen Pictures", "Full Res", "Insert"] {
        assert!(
            ide_texts.iter().any(|(t, _)| t.contains(expected_btn)),
            "Expected {:?} button in SpaceIDE toolbar! Texts: {:?}",
            expected_btn,
            ide_texts
        );
    }

    // Locate the centered card's right edge (`card_title_rect` is inside the 520px box)
    let mut rects = Vec::new();
    for cs in &out.shapes {
        collect_rounded_rects(&cs.shape, &mut rects);
    }
    let box_rect = rects
        .iter()
        .map(|(r, _, _)| *r)
        .find(|r| (r.width() - 520.0).abs() < 8.0 && r.height() >= 110.0 && r.top() > 90.0)
        .expect("Expected 520px wide Hold Middle card rect on SpaceIDE visual canvas");

    let handle_start = Pos2::new(box_rect.right() - 2.0, box_rect.center().y);
    let handle_drag_to = Pos2::new(handle_start.x + 80.0, handle_start.y);

    // Simulate mouse press + drag + release on the right-edge resize handle of the Hold Middle card!
    let _ = ctx.run(
        egui::RawInput {
            screen_rect: Some(viewport),
            events: vec![
                egui::Event::PointerMoved(handle_start),
                egui::Event::PointerButton {
                    pos: handle_start,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            ..Default::default()
        },
        |ctx| {
            let _ = ws.render_ui(ctx, false);
        },
    );
    let _ = ctx.run(
        egui::RawInput {
            screen_rect: Some(viewport),
            events: vec![egui::Event::PointerMoved(handle_drag_to)],
            ..Default::default()
        },
        |ctx| {
            let _ = ws.render_ui(ctx, false);
        },
    );
    let _ = ctx.run(
        egui::RawInput {
            screen_rect: Some(viewport),
            events: vec![egui::Event::PointerButton {
                pos: handle_drag_to,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
            ..Default::default()
        },
        |ctx| {
            let _ = ws.render_ui(ctx, false);
        },
    );
    let _ = ctx.run(
        egui::RawInput {
            screen_rect: Some(viewport),
            ..Default::default()
        },
        |ctx| {
            let _ = ws.render_ui(ctx, false);
        },
    );

    let updated_card = ws
        .ast
        .as_ref()
        .expect("valid AST")
        .get_by_path(&[0, 0])
        .expect("Hold Middle card");
    let new_max_w = updated_card.f32_prop("max_width").unwrap_or(0.0);
    assert!(
        new_max_w > 600.0,
        "Dragging right handle on Hold Middle box with mouse MUST increase max_width in px (was 520px, expected > 600px, got {}px)! SML:\n{}",
        new_max_w,
        ws.raw_sml
    );

    // Select the `<image>` element (`[0, 1]`) and toggle Full Resolution!
    ws.selected_path = Some(vec![0, 1]);
    assert!(ws.toggle_selected_full_resolution());
    assert!(
        ws.raw_sml.contains("full_resolution: true"),
        "Toggling Full Resolution must write `full_resolution: true` into SML!"
    );
    assert!(ws.toggle_selected_full_resolution());
    assert!(
        !ws.raw_sml.contains("full_resolution"),
        "Toggling Full Resolution a second time must return to optimized cache mode!"
    );

    // Verify `↩ Undo` & `↪ Redo` step back through Full Resolution toggle AND Hold-Middle mouse resize!
    assert!(ws.can_undo());
    assert!(ws.undo());
    assert!(
        ws.raw_sml.contains("full_resolution: true"),
        "First Undo should restore `full_resolution: true`!"
    );
    assert!(ws.undo());
    assert!(!ws.raw_sml.contains("full_resolution"));
    assert!(ws.undo());
    let restored_w = ws
        .ast
        .as_ref()
        .unwrap()
        .get_by_path(&[0, 0])
        .unwrap()
        .f32_prop("max_width")
        .unwrap_or(0.0);
    assert!(
        (restored_w - 520.0).abs() < 1.0,
        "Undo must restore Hold Middle card max_width back to 520px, got {}px!",
        restored_w
    );
    assert!(ws.can_redo());
    assert!(ws.redo());
}

#[test]
fn test_zen_picture_studio_templates_and_pictorial_elements_render_cleanly() {
    use space_browser::image_cache::try_decode_animated_gif_file;
    use space_browser::zen_templates::{build_zen_starter_templates, ensure_zen_demo_assets};

    let assets = ensure_zen_demo_assets();
    assert!(Path::new(&assets.lotus_png).is_file());
    assert!(Path::new(&assets.wave_overlay_png).is_file());
    assert!(Path::new(&assets.rollover_idle_png).is_file());
    assert!(Path::new(&assets.rollover_hover_png).is_file());
    assert!(Path::new(&assets.sparkle_gif).is_file());

    // Verify generated GIF decodes as a multi-frame animation!
    let decoded_gif = try_decode_animated_gif_file(Path::new(&assets.sparkle_gif))
        .expect("Generated Zen sparkle_gif must decode as multi-frame animated GIF");
    assert!(decoded_gif.frames.len() >= 4);
    assert!(decoded_gif.total_duration_ms >= 200);

    let templates = build_zen_starter_templates();
    assert_eq!(templates.len(), 10, "Expected 10 CSS Zen Garden-inspired starter templates");

    let ctx = egui::Context::default();
    space_browser::fonts::install_standard_fonts(&ctx);
    for tpl in &templates {
        let parsed = SmlParser::new(&tpl.sml)
            .parse_document()
            .unwrap_or_else(|e| panic!("Template {:?} failed to parse: {}", tpl.name, e));
        assert!(!parsed.children.is_empty());

        let mut app = SpaceBrowserApp::default();
        app.load_sml_document(tpl.sml.clone(), &format!("space://{}.space", tpl.id));

        for width in [640.0_f32, 960.0, 1280.0, 1440.0] {
            let vp = Rect::from_min_size(Pos2::ZERO, Vec2::new(width, 900.0));
            let out = render_steady(&ctx, &mut app, vp);
            for (txt, r) in collect_texts_from_output(&out.shapes) {
                assert!(
                    r.right() <= vp.right() + 2.0,
                    "Zen template {:?} overflowed right edge at width {}: {:?} -> {:?}",
                    tpl.id,
                    width,
                    txt,
                    r
                );
            }
        }

        // Also render inside SpaceIDE visual canvas without errors
        let mut ide = SpaceIdeWorkspace::default();
        ide.load_sml_source(tpl.sml.clone(), None);
        let ide_vp = Rect::from_min_size(Pos2::ZERO, Vec2::new(1440.0, 900.0));
        for _ in 0..2 {
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(ide_vp),
                    ..Default::default()
                },
                |ctx| {
                    let _ = ide.render_ui(ctx, false);
                },
            );
        }
        assert!(ide.ast.is_ok(), "SpaceIDE AST error on template {:?}", tpl.id);
    }

    // Verify explicit `height: 50px` on a picture `banner` is honored in BOTH SpaceIDE and SpaceBrowser,
    // and that `panel "Visual Navigation"` centers & stacks its `sticker` and `rollover_button` children!
    let mut custom_sml = templates[1]
        .sml
        .replace(
            "banner \"\" (src: \"media/Spatial_design_drawing_equipment_06705311_2K.jpg\", radius: 16px, dim: 0.0, full_resolution: true) {}",
            "banner \"\" (span: 12, align: left, wrap: true, height: 50px, radius: 16px, src: \"media/Spatial_design_drawing_equipment_06705311_2K.jpg\", dim: 0.0)",
        );
    let mut app_50 = SpaceBrowserApp::default();
    app_50.load_sml_document(custom_sml.clone(), "space://conservatory.space");
    let vp_50 = Rect::from_min_size(Pos2::ZERO, Vec2::new(1440.0, 900.0));
    let mut browser_out = None;
    for step in 0..6 {
        if step > 0 {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        browser_out = Some(ctx.run(
            egui::RawInput {
                screen_rect: Some(vp_50),
                time: Some(step as f64 * 0.02),
                ..Default::default()
            },
            |ctx| app_50.render_ui(ctx, None),
        ));
    }
    let b_out = browser_out.unwrap();
    let b_texts = collect_texts_from_output(&b_out.shapes);
    let b_explore = b_texts
        .iter()
        .find(|(t, _)| t.trim() == "Explore Gallery")
        .expect("Browser Explore Gallery")
        .1;
    let b_watch = b_texts
        .iter()
        .find(|(t, _)| t.trim() == "Watch Motion")
        .expect("Browser Watch Motion")
        .1;
    // Explore Gallery and Watch Motion must stack vertically and be horizontally aligned (centered inside panel)
    assert!(
        b_watch.top() > b_explore.bottom() && (b_explore.center().x - b_watch.center().x).abs() < 4.0,
        "Expected Explore Gallery and Watch Motion to stack vertically & center in SpaceBrowser! explore={:?}, watch={:?}",
        b_explore,
        b_watch
    );
    // Verify the 4-column `panel "Visual Navigation"` and 8-column `card "So What Is This About?"`
    // sit side-by-side with the exact grid gap (18px) and NEVER drift apart on wide viewports!
    let mut b_frame_rects = Vec::new();
    for cs in &b_out.shapes {
        if let egui::epaint::Shape::Rect(r) = &cs.shape {
            if r.rect.height() > 180.0 && r.rect.top() > 140.0 {
                b_frame_rects.push(r.rect);
            }
        }
    }
    let left_panel_rect = b_frame_rects
        .iter()
        .find(|r| r.left() < 100.0 && r.width() > 350.0 && r.width() < 560.0)
        .unwrap_or_else(|| panic!("Expected 4/12 left panel rect in SpaceBrowser, got {:?}", b_frame_rects));
    let right_card_rect = b_frame_rects
        .iter()
        .find(|r| r.left() > left_panel_rect.right() && r.width() > 780.0)
        .unwrap_or_else(|| panic!("Expected full-width 8/12 right card rect in SpaceBrowser, got {:?}", b_frame_rects));
    let col_gap_px = right_card_rect.left() - left_panel_rect.right();
    assert!(
        (col_gap_px - 18.0).abs() < 4.0,
        "4/12 panel and 8/12 card must sit 18px apart (never drift apart!), got gap={}px (left={:?}, right={:?})",
        col_gap_px,
        left_panel_rect,
        right_card_rect
    );

    let mut ide_50 = SpaceIdeWorkspace::default();
    ide_50.load_sml_source(std::mem::take(&mut custom_sml), None);
    let mut ide_out = None;
    for step in 0..6 {
        if step > 0 {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        ide_out = Some(ctx.run(
            egui::RawInput {
                screen_rect: Some(vp_50),
                time: Some(step as f64 * 0.02),
                ..Default::default()
            },
            |ctx| {
                let _ = ide_50.render_ui(ctx, false);
            },
        ));
    }
    let i_out = ide_out.unwrap();
    let mut i_meshes = Vec::new();
    for cs in &i_out.shapes {
        collect_mesh_rects(&cs.shape, &mut i_meshes);
    }
    // Banner image mesh in SpaceIDE must be ~50px tall when `height: 50px` is set!
    assert!(
        i_meshes.iter().any(|r| r.width() > 600.0 && (r.height() - 50.0).abs() < 4.0),
        "Expected 50px-tall banner mesh in SpaceIDE when `height: 50px` is set! Meshes: {:?}",
        i_meshes
    );
    let i_texts = collect_texts_from_output(&i_out.shapes);
    let i_vis_nav = i_texts
        .iter()
        .find(|(t, _)| t.trim() == "VISUAL NAVIGATION")
        .expect("IDE VISUAL NAVIGATION")
        .1;
    let i_explore = i_texts
        .iter()
        .find(|(t, _)| t.trim() == "Explore Gallery")
        .expect("IDE Explore Gallery")
        .1;
    let i_watch = i_texts
        .iter()
        .find(|(t, _)| t.trim() == "Watch Motion")
        .expect("IDE Watch Motion")
        .1;
    // Explore Gallery & Watch Motion must be centered under VISUAL NAVIGATION in SpaceIDE!
    assert!(
        (i_explore.center().x - i_vis_nav.center().x).abs() < 12.0
            && (i_watch.center().x - i_vis_nav.center().x).abs() < 12.0,
        "Expected Explore Gallery & Watch Motion centered under VISUAL NAVIGATION in SpaceIDE! vis_nav={:?}, explore={:?}, watch={:?}",
        i_vis_nav,
        i_explore,
        i_watch
    );
    // And "Animated Accent" must NOT render as a plain text fallback inside the row!
    assert!(
        !i_texts.iter().any(|(t, r)| r.left() < 1050.0 && t.trim() == "Animated Accent"),
        "Animated Accent GIF inside row must render as its animated GIF image, not plain text fallback! Texts: {:?}",
        i_texts
    );
}

#[test]
fn test_modern_google_uk_homepage_html_conversion_and_ide_canvas_fidelity() {
    use space_browser::html_converter::convert_html_to_sml_with_base;

    let modern_google_uk_html = r##"<!doctype html>
<html itemscope="" itemtype="http://schema.org/WebPage" lang="en-GB">
<head>
    <title>Google</title>
    <style>
        body{background:#fff;color:#202124;font-family:arial,sans-serif;margin:0}
        @media(prefers-color-scheme:dark){body{background:#202124;color:#bdc1c6}.gNO89b,.RNmpXc{background-color:#303134;border:1px solid #303134;color:#e8eaed}textarea{background:#303134;color:#e8eaed}}
        .L3eUgb{display:flex;flex-direction:column;min-height:100vh}
        .Ne6nSd{display:flex;align-items:center;padding:6px}
        a.MV3Tnb{display:inline-block;padding:5px;margin:0 5px;color:#202124;text-decoration:none;font-size:14px}
        .LX3sZb{display:inline-block;flex-grow:1}
        #gb{float:right}
        .LS8OJ{display:flex;flex-direction:column;align-items:center}
        .k1zIA{height:100%;margin-top:auto}
        .gNO89b,.RNmpXc{background-color:#f8f9fa;border:1px solid #f8f9fa;border-radius:4px;color:#3c4043;font-size:14px;margin:11px 4px;padding:0 16px;height:36px}
        .c93Gbe{background:#f2f2f2}
        .uU7dJb{padding:15px 30px;border-bottom:1px solid #dadce0;font-size:15px;color:#202124}
        .KxwPGc{display:flex;flex-wrap:wrap;justify-content:space-between}
        .AghGtd{justify-content:flex-start;min-width:30%;order:1}
        .iTjxkf{order:2}
        @media only screen and (max-width:1200px){.KxwPGc{justify-content:space-evenly}.iTjxkf{width:100%;justify-content:center}}
        a.pHiOh{color:#202124;padding:15px;text-decoration:none;font-size:14px}
    </style>
</head>
<body>
<div class="L3eUgb">
    <div class="o3j99 n1xJcf Ne6nSd">
        <a class="MV3Tnb" href="https://about.google/">About</a>
        <a class="MV3Tnb" href="https://store.google.com/GB">Store</a>
        <div class="LX3sZb">
            <div id="gb">
                <div>
                    <div>
                        <a class="gb_Z" href="https://mail.google.com/mail/">Gmail</a>
                        <a class="gb_Z" href="https://www.google.co.uk/imghp">Images</a>
                    </div>
                    <div>
                        <div id="gbwa">
                            <a class="gb_d" aria-label="Google apps" href="https://www.google.co.uk/intl/en/about/products">
                                <svg class="gb_h" focusable="false" viewBox="0 0 24 24"><path d="M6,8c1.1,0 2,-0.9 2,-2s-0.9,-2 -2,-2 -2,0.9 -2,2 0.9,2 2,2zM12,20c1.1,0 2,-0.9 2,-2s-0.9,-2 -2,-2 -2,0.9 -2,2 0.9,2 2,2z"></path></svg>
                            </a>
                        </div>
                        <a class="gb_Ta" href="https://accounts.google.com/ServiceLogin">Sign in</a>
                    </div>
                </div>
                <iframe role="presentation" frameborder="0" scrolling="no" name="callout" src="https://ogs.google.co.uk/widget/callout"></iframe>
            </div>
        </div>
    </div>
    <div class="o3j99 LLD4me yr19Zb LS8OJ">
        <div class="k1zIA rSk4se">
            <svg class="lnXdpd" alt="Google" height="92" viewBox="0 0 272 92" width="272" xmlns="http://www.w3.org/2000/svg">
                <path fill="#4285F4" d="M115.75 47.18c0 12.77-9.99 22.18-22.25 22.18s-22.25-9.41-22.25-22.18C71.25 34.32 81.24 25 93.5 25s22.25 9.32 22.25 22.18zm-9.74 0c0-7.98-5.79-13.44-12.51-13.44S80.99 39.2 80.99 47.18c0 7.9 5.79 13.44 12.51 13.44s12.51-5.55 12.51-13.44z"/>
                <path fill="#EA4335" d="M258.5 54.6a24 24 0 01-21 12c-12.6 0-22.3-9.3-22.3-22.2 0-13.1 9.5-22.2 21.2-22.2 11.8 0 17.5 7.5 19.6 12.6l-29.6 12.2a12 12 0 0020.4 3.4l11.7 4.2z"/>
            </svg>
        </div>
    </div>
    <div class="o3j99 ikrT4e om7nvf">
        <form action="/search" method="GET" role="search">
            <div>
                <div class="RNNXgb">
                    <textarea class="gLFyf" name="q" rows="1" aria-label="Search" title="Search"></textarea>
                </div>
                <div class="UUbT9">
                    <div class="aajZCb">
                        <div class="tfB0Bf">
                            <center>
                                <input class="gNO89b" value="Google Search" name="btnK" type="submit">
                                <input class="RNmpXc" value="I'm Feeling Lucky" name="btnI" type="submit">
                            </center>
                        </div>
                    </div>
                </div>
                <div class="FPdoLc lJ9FBc">
                    <center>
                        <input class="gNO89b" value="Google Search" aria-label="Google Search" name="btnK" type="submit">
                        <input class="RNmpXc" value="I'm Feeling Lucky" aria-label="I'm Feeling Lucky" name="btnI" type="submit">
                    </center>
                </div>
            </div>
        </form>
    </div>
    <div class="o3j99 c93Gbe">
        <div class="uU7dJb">United Kingdom</div>
        <div class="KxwPGc SSwjIe">
            <div class="KxwPGc AghGtd">
                <a class="pHiOh" href="https://ads.google.com/">Advertising</a>
                <a class="pHiOh" href="https://www.google.co.uk/services/">Business</a>
                <a class="pHiOh" href="https://google.com/search/howsearchworks/">How Search works</a>
            </div>
            <div class="KxwPGc iTjxkf">
                <a class="pHiOh" href="https://ai.google/">
                    <img src="data:image/gif;base64,R0lGODlhAQABAIAAAP///////yH5BAEKAAEALAAAAAABAAEAAAICTAEAOw==" alt="" height="14" width="14">
                    <span>Build, create, and do more with AI tools from Google</span>
                </a>
            </div>
            <div class="KxwPGc iTjxkf">
                <a class="pHiOh" href="https://policies.google.com/privacy">Privacy</a>
                <a class="pHiOh" href="https://policies.google.com/terms">Terms</a>
                <g-popup>
                    <div><a class="pHiOh" href="https://www.google.co.uk/preferences">Settings</a></div>
                    <g-menu role="menu"><div>Dark theme: Off</div></g-menu>
                </g-popup>
            </div>
        </div>
    </div>
</div>
</body>
</html>"##;

    let sml = convert_html_to_sml_with_base(modern_google_uk_html, Some("https://www.google.co.uk/"));

    // 1. Minified `@media(prefers-color-scheme:dark)` must NOT leak `#303134` onto light Google homepage!
    assert!(sml.contains("mode: light"), "Expected mode: light:\n{}", sml);
    assert!(
        !sml.contains("#303134"),
        "Minified @media(prefers-color-scheme:dark) leaked #303134 into light SML:\n{}",
        sml
    );
    assert!(
        !sml.contains("Dark theme: Off"),
        "Hidden <g-menu> popup leaked into SML:\n{}",
        sml
    );
    assert!(
        !sml.contains("grid (columns: \"12\""),
        "Google homepage plain link/button flex bars must convert to <row>, never 12-col wireframe <grid>:\n{}",
        sml
    );
    assert!(
        sml.contains("alt: \"Google\"") && sml.contains("align: \"center\""),
        "Google SVG logo must convert to a centered image:\n{}",
        sml
    );

    let ctx = egui::Context::default();
    space_browser::fonts::install_standard_fonts(&ctx);
    let vp = Rect::from_min_size(Pos2::ZERO, Vec2::new(1360.0, 960.0));

    // 2. Verify inside SpaceIDE Visual Canvas (exact view from user's screenshot!)
    let mut ide = SpaceIdeWorkspace::from_sml_source(sml.clone(), None);
    ide.show_code_panel = false;
    let mut last_ide_out = None;
    for step in 0..4 {
        last_ide_out = Some(ctx.run(
            egui::RawInput {
                screen_rect: Some(vp),
                time: Some(step as f64 * 0.016),
                ..Default::default()
            },
            |ctx| {
                let _ = ide.render_ui(ctx, false);
            },
        ));
    }
    let ide_out = last_ide_out.unwrap();
    let ide_texts = collect_texts_from_output(&ide_out.shapes);

    // No literal `"link"` fallback button label or `:: link` wireframe card header!
    assert!(
        !ide_texts.iter().any(|(t, _)| t.trim() == "link" || t.contains(":: link")),
        "Unexpected literal 'link' or ':: link' card header in SpaceIDE canvas: {:?}",
        ide_texts
    );

    // Top bar items must sit on the same horizontal row in strict Left-to-Right order!
    let r_about = ide_texts.iter().find(|(t, _)| t.trim() == "About").expect("About").1;
    let r_store = ide_texts.iter().find(|(t, _)| t.trim() == "Store").expect("Store").1;
    let r_gmail = ide_texts.iter().find(|(t, _)| t.trim() == "Gmail").expect("Gmail").1;
    let r_images = ide_texts.iter().find(|(t, _)| t.trim() == "Images").expect("Images").1;
    let r_signin = ide_texts.iter().find(|(t, _)| t.trim() == "Sign in").expect("Sign in").1;

    assert!(
        (r_about.center().y - r_signin.center().y).abs() < 12.0,
        "Top header links must sit on one horizontal row! About={:?}, SignIn={:?}",
        r_about,
        r_signin
    );
    assert!(
        r_about.left() < r_store.left()
            && r_store.right() < r_gmail.left()
            && r_gmail.left() < r_images.left()
            && r_images.left() < r_signin.left(),
        "Top header items must be Left-to-Right (About < Store < Gmail < Images < Sign in), got About={:?} Store={:?} Gmail={:?} Images={:?} SignIn={:?}",
        r_about,
        r_store,
        r_gmail,
        r_images,
        r_signin
    );

    // Google Search & I'm Feeling Lucky must sit side-by-side on ONE centered row (no duplicate hidden buttons)!
    let gs_matches: Vec<_> = ide_texts
        .iter()
        .filter(|(t, _)| t.trim() == "Google Search")
        .collect();
    assert_eq!(
        gs_matches.len(),
        1,
        "Expected exactly 1 visible 'Google Search' button (hidden .UUbT9 must be skipped), got {:?}",
        gs_matches
    );
    let r_gs = gs_matches[0].1;
    let r_lucky = ide_texts
        .iter()
        .find(|(t, _)| t.trim() == "I'm Feeling Lucky")
        .expect("I'm Feeling Lucky")
        .1;
    assert!(
        (r_gs.center().y - r_lucky.center().y).abs() < 8.0 && r_gs.right() < r_lucky.left(),
        "Google Search and I'm Feeling Lucky must sit side-by-side on the same row! gs={:?}, lucky={:?}",
        r_gs,
        r_lucky
    );
    let pair_center_x = (r_gs.left() + r_lucky.right()) * 0.5;
    assert!(
        (pair_center_x - vp.width() * 0.5).abs() < 48.0,
        "Submit button pair must be horizontally centered! pair_center_x={}, vp_mid={}",
        pair_center_x,
        vp.width() * 0.5
    );

    // Search input pill must be centered and NOT pitch-black!
    let r_search_icon = ide_texts.iter().find(|(t, _)| t.contains('🔍')).expect("🔍 search pill").1;
    assert!(
        r_search_icon.left() > vp.width() * 0.22,
        "Search pill must be centered (not flush left), got icon rect {:?}",
        r_search_icon
    );

    // Footer links must all render cleanly with no overflow!
    for footer_lbl in [
        "United Kingdom",
        "Advertising",
        "Business",
        "How Search works",
        "Build, create, and do more with AI tools from Google",
        "Privacy",
        "Terms",
        "Settings",
    ] {
        let fr = ide_texts
            .iter()
            .find(|(t, _)| t.trim() == footer_lbl)
            .unwrap_or_else(|| panic!("Missing footer item {:?} in SpaceIDE: {:?}", footer_lbl, ide_texts))
            .1;
        assert!(
            fr.right() <= vp.right() - 12.0,
            "Footer item {:?} overflowed viewport right edge: {:?}",
            footer_lbl,
            fr
        );
    }

    // 3. Also verify inside SpaceBrowserApp!
    let mut app = SpaceBrowserApp::default();
    app.load_sml_document(sml, "https://www.google.co.uk/");
    let browser_out = render_steady(&ctx, &mut app, vp);
    let b_texts = collect_texts_from_output(&browser_out.shapes);
    let b_gmail = b_texts.iter().find(|(t, _)| t.trim() == "Gmail").expect("Browser Gmail").1;
    let b_signin = b_texts.iter().find(|(t, _)| t.trim() == "Sign in").expect("Browser Sign in").1;
    let b_gs = b_texts.iter().find(|(t, _)| t.trim() == "Google Search").expect("Browser Google Search").1;
    let b_lucky = b_texts.iter().find(|(t, _)| t.trim() == "I'm Feeling Lucky").expect("Browser Lucky").1;
    assert!(b_gmail.left() < b_signin.left());
    assert!((b_gs.center().y - b_lucky.center().y).abs() < 8.0 && b_gs.right() < b_lucky.left());
}

#[test]
fn test_space_mesh_routing_status_badge_and_offline_store_and_forward_ui() {
    use space_browser::mesh_router::{
        candidate_paths, MeshStatus, PageFormat, DEFAULT_MESH_SHARED_KEY,
    };

    // 1. Verify unified `candidate_paths` fallback across `.space`, `.sml`, `.html`, `.php`, and bare domains
    assert_eq!(
        candidate_paths("/synth.space"),
        vec![
            ("/synth.space".to_string(), PageFormat::SpaceNative),
            ("/synth.sml".to_string(), PageFormat::SpaceNative),
            ("/synth.html".to_string(), PageFormat::WebStandard),
            ("/synth.php".to_string(), PageFormat::WebStandard),
        ]
    );
    assert_eq!(
        candidate_paths("/"),
        vec![
            ("/index.space".to_string(), PageFormat::SpaceNative),
            ("/index.sml".to_string(), PageFormat::SpaceNative),
            ("/index.html".to_string(), PageFormat::WebStandard),
            ("/index.php".to_string(), PageFormat::WebStandard),
        ]
    );

    let ctx = egui::Context::default();
    space_browser::fonts::install_standard_fonts(&ctx);
    let vp = Rect::from_min_size(Pos2::ZERO, Vec2::new(1460.0, 900.0));

    let mut app = SpaceBrowserApp::default();

    // 2. Default StandardWeb badge (`🌐 Web`) sits cleanly next to URL capsule bar with zero right-edge overflow
    let out_std = render_steady(&ctx, &mut app, vp);
    let texts_std = collect_texts_from_output(&out_std.shapes);
    let badge_std = texts_std
        .iter()
        .find(|(t, _)| t.contains("🌐 Web"))
        .expect("Expected '🌐 Web' MeshStatus badge in Row 1");
    let go_btn = texts_std
        .iter()
        .find(|(t, r)| t.trim() == "Go" && r.top() < 120.0)
        .expect("Expected 'Go' button in Row 1");
    assert!(
        badge_std.1.right() <= go_btn.1.left() + 4.0 && go_btn.1.right() < vp.right(),
        "Mesh badge must sit immediately left of 'Go' button inside Row 1: badge={:?}, go={:?}",
        badge_std,
        go_btn
    );

    // 3. VerifiedOnline (`🛡 <8-hex>`) and ServingMirror (`🪞 Mirror`) badges render cleanly in Row 1
    let demo_pk = [0xAB_u8; 32];
    app.set_mesh_status(MeshStatus::VerifiedOnline(demo_pk));
    let out_ver = render_steady(&ctx, &mut app, vp);
    let texts_ver = collect_texts_from_output(&out_ver.shapes);
    assert!(
        texts_ver.iter().any(|(t, _)| t.contains("🛡 abababab")),
        "Expected verified Ed25519 pubkey badge '🛡 abababab', got {:?}",
        texts_ver
    );

    app.set_mesh_status(MeshStatus::ServingMirror);
    let out_mir = render_steady(&ctx, &mut app, vp);
    let texts_mir = collect_texts_from_output(&out_mir.shapes);
    assert!(
        texts_mir.iter().any(|(t, _)| t.contains("🪞 Mirror")),
        "Expected '🪞 Mirror' badge in Row 1"
    );

    // 4. Navigate to an offline `.space` mesh domain (`studio.space/synth.space`):
    //    Interceptor bypasses ICANN DNS, detects offline peer, switches to `MeshStatus::OfflineQueued`,
    //    and renders the native Store-and-Forward Node Portal!
    app.navigate_to("studio.space/synth.space");
    for _ in 0..20 {
        if app.current_mesh_status() == MeshStatus::OfflineQueued {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(15));
        let _ = render_steady(&ctx, &mut app, vp);
    }
    let out_off = render_steady(&ctx, &mut app, vp);
    assert_eq!(app.current_mesh_status(), MeshStatus::OfflineQueued);
    let texts_off = collect_texts_from_output(&out_off.shapes);
    assert!(
        texts_off.iter().any(|(t, _)| t.contains("📦 Queued")),
        "Expected '📦 Queued' badge in Row 1 when viewing offline .space host"
    );
    assert!(
        texts_off
            .iter()
            .any(|(t, _)| t.contains("studio.space is Currently Offline")),
        "Expected Offline Store-and-Forward Portal hero on canvas"
    );

    // 5. Submit encrypted Store-and-Forward payload via `submit_to_mesh_or_queue` (Step 5)
    //    and verify ChaCha20-Poly1305 encryption + Ed25519 signature inside `PersistentQueue`!
    let msg_json = br#"{"type":"bbs_post","author":"@anne.space","body":"Hello sovereign mesh!"}"#;
    let pkt_id = app
        .submit_to_mesh_or_queue("studio.space", "/synth.space", msg_json)
        .expect("Encrypted MeshPacket must enqueue into sled PersistentQueue");
    assert!(pkt_id > 0);
    assert_eq!(app.packet_queue.pending_count(), 1);

    let pending = app.packet_queue.list_pending_packets();
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].dest_space, "studio.space");
    assert_eq!(
        pending[0].sender_pubkey,
        app.node_Identity.verifying_key().to_bytes()
    );
    let decrypted = pending[0]
        .verify_and_decrypt(&DEFAULT_MESH_SHARED_KEY)
        .expect("Queued MeshPacket must verify Ed25519 signature & decrypt ChaCha20-Poly1305");
    assert_eq!(decrypted, msg_json);

    let out_queued = render_steady(&ctx, &mut app, vp);
    let texts_queued = collect_texts_from_output(&out_queued.shapes);
    assert!(
        texts_queued.iter().any(|(t, _)| t.contains("📦 Queued (1)")),
        "Expected '📦 Queued (1)' badge after queuing encrypted packet"
    );
}

fn collect_mesh_rects(shape: &egui::Shape, out: &mut Vec<Rect>) {
    match shape {
        egui::Shape::Mesh(m) => {
            if !matches!(m.texture_id, egui::TextureId::Managed(0)) {
                out.push(m.calc_bounds());
            }
        }
        egui::Shape::Vec(v) => {
            for s in v {
                collect_mesh_rects(s, out);
            }
        }
        _ => {}
    }
}

fn write_solid_png(path: &Path, w: u32, h: u32, rgba: [u8; 4]) {
    let mut img = image::RgbaImage::new(w, h);
    for px in img.pixels_mut() {
        *px = image::Rgba(rgba);
    }
    img.save(path).expect("write test PNG");
}

#[test]
fn test_goldsmiths_article_html_conversion_and_ide_image_sizing() {
    let tmp_dir =
        std::env::temp_dir().join(format!("space_goldsmiths_test_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp_dir);
    let css_dir = tmp_dir.join("static").join("css");
    let img_dir = tmp_dir.join("static").join("img");
    let media_dir = tmp_dir.join("media");
    std::fs::create_dir_all(&css_dir).expect("create css_dir");
    std::fs::create_dir_all(&img_dir).expect("create img_dir");
    std::fs::create_dir_all(&media_dir).expect("create media_dir");

    let logo_png = img_dir.join("logo.png");
    let hero_png = img_dir.join("news-icon.png");
    let scream_png = media_dir.join("the-scream-frameless.png");
    let psych_png = media_dir.join("bsc-psychology.png");

    write_solid_png(&logo_png, 150, 38, [24, 24, 24, 255]);
    write_solid_png(&hero_png, 480, 320, [74, 114, 102, 255]);
    write_solid_png(&scream_png, 960, 540, [214, 126, 28, 255]);
    write_solid_png(&psych_png, 320, 200, [82, 108, 148, 255]);

    // External stylesheet testing relative `url(../img/logo.png)` resolution against `/static/css/all.css`,
    // `.visuallyhidden` clip hiding, `.hero--news` 3-track `minmax()` grid, dark `#30302f` breadcrumb,
    // and responsive `img { width: 100%; height: auto; }`!
    let ext_css = r#"
        body { background: #f4f4f2; color: #333333; font-family: Arial, sans-serif; }
        .visuallyhidden { position: absolute; width: 1px; height: 1px; overflow: hidden; clip: rect(0 0 0 0); }
        .site-logo { display: block; width: 150px; height: 38px; text-indent: -9999px; background-image: url(../img/logo.png); }
        .breadcrumb { background-color: #30302f; }
        .hero { background-color: #3d3d3d; color: #ffffff; display: grid; }
        .hero--news { grid-template-columns: minmax(50px, auto) 1fr minmax(450px, auto); }
        .media-block img { width: 100%; height: auto; }
        .primary-content { float: left; width: 66.666%; }
        .secondary-content { float: right; width: 33.333%; }
        .card-box { background: #ffffff; padding: 16px; margin-bottom: 16px; }
    "#;
    let css_file = css_dir.join("all.css");
    std::fs::write(&css_file, ext_css).expect("write all.css");

    let root_file_url = format!("file://{}/news/2026/i2-media-frameless/index.html", tmp_dir.display());
    let css_rel_href = "../../../static/css/all.css";
    let hero_url = format!("file://{}", hero_png.display());
    let scream_url = format!("file://{}", scream_png.display());
    let psych_url = format!("file://{}", psych_png.display());

    let gold_html = format!(
        r##"<!DOCTYPE html>
<html class="no-js" lang="en">
<head>
    <title>Research finds that unsettling art is most enjoyable | Goldsmiths, University of London</title>
    <link rel="stylesheet" href="{css_rel_href}">
</head>
<body>
    <a id="skiptocontent" class="visuallyhidden" href="#maincontent">skip to main content</a>
    <header class="header">
        <a href="/"><span class="site-logo header__logo">Goldsmiths - University of London</span></a>
        <nav class="top-nav">
            <ul>
                <li><a href="/students/">Students, Staff and Alumni</a></li>
            </ul>
        </nav>
        <div class="header__primary-nav">
            <ul>
                <li><a href="/study/">Study</a></li>
                <li><a href="/course-finder/">Course finder</a></li>
                <li><a href="/international/">International</a></li>
                <li><a href="/more/">More</a></li>
                <li><a href="/search/">Search</a></li>
            </ul>
        </div>
    </header>

    <div class="breadcrumb">
        <div class="breadcrumb-wrapper">
            <h2 class="visuallyhidden">Breadcrumbs</h2>
            <nav class="secondary-nav" aria-label="Breadcrumb">
                <ul>
                    <li class="expanded">
                        <a href="/about/">About us</a>
                        <ul role="menu" aria-label="About us submenu">
                            <li><a href="/about/contact/">Contact</a></li>
                            <li><a href="/about/governance/">Governance</a></li>
                            <li><a href="/about/executive-board/">Executive Board</a></li>
                        </ul>
                    </li>
                    <li><a href="/news/">News</a></li>
                    <li class="active"><a href="/news/2026/i2-media-frameless/">i2 media frameless</a></li>
                </ul>
            </nav>
        </div>
    </div>

    <main id="maincontent">
        <h2 class="visuallyhidden">Primary page content</h2>
        <article>
            <header class="section hero hero--news">
                <div class="hero__content">
                    <h1>Research finds that unsettling art is most enjoyable</h1>
                </div>
                <div class="hero__image" style="background-image:url('{hero_url}');"></div>
            </header>

            <div class="content-wrapper">
                <div class="primary-content">
                    <p>Researchers from i2 media – based within Psychology at Goldsmiths – conducted a study at immersive art experience FRAMELESS.</p>
                    <figure class="media-block">
                        <div class="media-block__media" style="background-image:url('{scream_url}');">
                            <img alt="The Scream at FRAMELESS"
                                 src="{scream_url}"
                                 srcset="{scream_url}?auto=format,compress&amp;w=480 480w, {scream_url}?auto=format,compress&amp;w=1200 1200w">
                        </div>
                        <figcaption>Visitors experiencing The Scream by Edvard Munch at FRAMELESS.</figcaption>
                    </figure>
                </div>

                <aside class="secondary-content">
                    <div class="card-box">
                        <p>Published: 3 Nov 2026</p>
                        <a href="/press/">Contact our press office</a>
                    </div>
                    <div class="card-box">
                        <h3>Study the subject</h3>
                        <a href="/ug/bsc-psychology/" aria-label="programme image">
                            <div class="teaser__image" style="background-image:url('{psych_url}');">
                                <img alt="" src="{psych_url}">
                            </div>
                        </a>
                        <a href="/ug/bsc-psychology/">BSc Psychology</a>
                    </div>
                </aside>
            </div>
        </article>
    </main>
</body>
</html>"##
    );

    let sml = convert_html_to_sml_with_base(&gold_html, Some(&root_file_url));

    // 1. Verify screen-reader-only chrome & collapsed dropdown submenus are NEVER dumped into SML!
    assert!(
        !sml.contains("skip to main content"),
        "Skip-to-content link must be stripped:\n{}",
        sml
    );
    assert!(
        !sml.contains("\"Breadcrumbs\"") && !sml.contains("Primary page content"),
        "Screen-reader `.visuallyhidden` headings must be stripped:\n{}",
        sml
    );
    assert!(
        !sml.contains("Governance") && !sml.contains("Executive Board"),
        "Collapsed `role=\"menu\"` submenu items must NOT expand into breadcrumb navbar:\n{}",
        sml
    );
    assert!(
        sml.contains("nav_link \"About us\"")
            && sml.contains("nav_link \"News\"")
            && sml.contains("nav_link \"i2 media frameless\""),
        "Top-level breadcrumb items must be preserved:\n{}",
        sml
    );
    assert!(
        sml.contains("navbar (align: \"left\", background: \"#30302f\")"),
        "Breadcrumb `<nav>` must inherit outer `#30302f` dark background without nested wrapper boxes:\n{}",
        sml
    );

    // 2. Verify external CSS relative `url(../img/logo.png)` resolved to `/static/img/logo.png`!
    assert!(
        sml.contains("logo.png"),
        "Brand logo from external stylesheet `url(../img/logo.png)` must resolve & emit as `image`:\n{}",
        sml
    );

    // 3. Verify hero 2-column dark `#3d3d3d` grid + white `<h1>` + 2-column `8/12 + 4/12` article + `<aside>`!
    assert!(
        sml.contains("background: \"#3d3d3d\""),
        "Hero banner must retain dark `#3d3d3d` background:\n{}",
        sml
    );
    assert!(
        sml.contains("h1 \"Research finds that unsettling art is most enjoyable\"")
            && sml.contains("color: \"#ffffff\""),
        "Hero `<h1>` inside dark `#3d3d3d` banner must inherit white `#ffffff` foreground:\n{}",
        sml
    );
    assert!(
        !sml.contains("programme image\" (href:"),
        "Image-only teaser `<a>` must emit linked `image`, NOT a plain text link \"programme image\":\n{}",
        sml
    );

    // 4. Open inside Built-in SpaceIDE on a 1600x1400 viewport and verify images render LARGE & proportional
    //    (NEVER squashed to `width: 100.0` pixels from `width: "100%"` or clamped to `260px` height)!
    let mut app = SpaceBrowserApp::default();
    app.load_sml_document(sml.clone(), &root_file_url);
    assert!(app.has_valid_ast(), "Converted Goldsmiths SML must parse cleanly:\n{}", sml);
    app.open_builtin_ide();

    let ctx = egui::Context::default();
    let vp = Rect::from_min_size(Pos2::ZERO, Vec2::new(1600.0, 1400.0));
    let mut last_out = None;
    for frame_i in 0..8 {
        if frame_i > 0 {
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        let raw_in = egui::RawInput {
            screen_rect: Some(vp),
            time: Some(frame_i as f64 * 0.03),
            ..Default::default()
        };
        last_out = Some(ctx.run(raw_in, |ctx| {
            app.render_ui(ctx, None);
        }));
    }
    let out = last_out.expect("rendered SpaceIDE frame");
    let mut mesh_rects = Vec::new();
    for cs in &out.shapes {
        collect_mesh_rects(&cs.shape, &mut mesh_rects);
    }

    // Brand logo (`150x38`) at top-left of header
    let brand_logo = mesh_rects
        .iter()
        .find(|r| (r.width() - 150.0).abs() < 4.0 && (r.height() - 38.0).abs() < 4.0)
        .unwrap_or_else(|| {
            panic!(
                "Expected crisp 150x38 brand logo in SpaceIDE header! Painted image meshes: {:?}",
                mesh_rects
            )
        });
    assert!(brand_logo.left() < 120.0);

    // Hero illustration (`480x320`, `width: "100%"` in right hero column) must be >= 350px wide (NEVER 100px)!
    let hero_mesh = mesh_rects
        .iter()
        .find(|r| r.left() > 350.0 && r.width() >= 350.0 && r.height() > 220.0)
        .unwrap_or_else(|| {
            panic!(
                "Expected wide right-column hero illustration (>= 350px wide, not 100px!) in SpaceIDE! Painted image meshes: {:?}",
                mesh_rects
            )
        });
    assert!(hero_mesh.width() >= 350.0);

    // Main exhibition photo (`960x540`, `width: "100%"` inside left 8/12 article column) must be >= 580px wide and > 320px tall!
    let full_col_photo = mesh_rects
        .iter()
        .find(|r| r.left() < 150.0 && r.width() >= 580.0 && r.height() > 320.0)
        .unwrap_or_else(|| {
            panic!(
                "Expected full-column-width article photo (>= 580px wide, > 320px tall) in SpaceIDE! Painted image meshes: {:?}",
                mesh_rects
            )
        });
    assert!(
        full_col_photo.width() >= 580.0 && full_col_photo.height() > 320.0,
        "Article photo was rendered too small: {:?}",
        full_col_photo
    );

    // Linked `<aside>` sidebar teaser photo (`320x200`, `width: "100%"` inside right 4/12 sidebar) must also render!
    let sidebar_photo = mesh_rects
        .iter()
        .find(|r| r.left() > full_col_photo.right() && r.width() >= 180.0)
        .unwrap_or_else(|| {
            panic!(
                "Expected linked sidebar teaser photo in right 4/12 `<aside>` column! Painted image meshes: {:?}",
                mesh_rects
            )
        });
    assert!(sidebar_photo.width() >= 180.0);

    // Verify 2-column article + `<aside>` sidebar sit side-by-side horizontally on the Visual Canvas (`x < 1100`)!
    let ide_texts = collect_texts_from_output(&out.shapes);
    let lead_txt = ide_texts
        .iter()
        .find(|(t, r)| r.left() < 1100.0 && t.contains("Researchers from i2 media"))
        .expect("Article lead paragraph rendered in SpaceIDE Visual Canvas");
    let aside_txt = ide_texts
        .iter()
        .find(|(t, r)| {
            r.left() < 1100.0
                && (t.contains("Study the subject") || t.contains("Published: 3 Nov 2026"))
        })
        .expect("Sidebar `<aside>` card rendered in SpaceIDE Visual Canvas");
    assert!(
        aside_txt.1.left() > lead_txt.1.left() + 300.0,
        "Expected `<aside>` sidebar to sit in right column beside article! lead={:?}, aside={:?}",
        lead_txt.1,
        aside_txt.1
    );

    let _ = std::fs::remove_dir_all(&tmp_dir);
}


#[test]
fn test_narrow_window_sql_table_buttons_never_wrap_vertically() {
    let mut app = SpaceBrowserApp::default();
    let ctx = egui::Context::default();

    for win_w in [960.0_f32, 1040.0_f32, 1280.0_f32] {
        let mut last_out = None;
        for frame_i in 0..3 {
            let raw_input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(win_w, 2600.0))),
                time: Some(frame_i as f64 * 0.016),
                ..Default::default()
            };
            last_out = Some(ctx.run(raw_input, |ctx| {
                app.render_ui(ctx, None);
            }));
        }

        let out = last_out.expect("frame output");
        let texts = collect_texts_from_output(&out.shapes);

        let refresh_btn = texts
            .iter()
            .find(|(t, _)| t.contains("Refresh"))
            .expect("Expected '⟳ Refresh' button text in sql_table");
        let edit_sql_btn = texts
            .iter()
            .find(|(t, _)| t.contains("Edit SQL"))
            .expect("Expected '🗄 Edit SQL' button text in sql_table");
        let sql_title = texts
            .iter()
            .find(|(t, _)| t.contains("Embedded Studio Catalog"))
            .expect("Expected 'Embedded Studio Catalog' title in sql_table");

        // Neither button may wrap vertically (1 character per line -> height > 40px, width < 30px)
        assert!(
            refresh_btn.1.width() > refresh_btn.1.height() && refresh_btn.1.height() < 32.0,
            "'⟳ Refresh' button wrapped vertically at window width {}! rect={:?}",
            win_w,
            refresh_btn.1
        );
        assert!(
            edit_sql_btn.1.width() > edit_sql_btn.1.height() && edit_sql_btn.1.height() < 32.0,
            "'🗄 Edit SQL' button wrapped vertically at window width {}! rect={:?}",
            win_w,
            edit_sql_btn.1
        );
        // Title must never intersect either button
        assert!(
            !sql_title.1.intersects(refresh_btn.1) && !sql_title.1.intersects(edit_sql_btn.1),
            "sql_table title overlapped buttons at window width {}! title={:?}, refresh={:?}, edit={:?}",
            win_w,
            sql_title.1,
            refresh_btn.1,
            edit_sql_btn.1
        );
    }
}

#[test]
fn test_left_tab_bar_toggle_plus_button_and_open_link_in_new_tab() {
    let mut app = SpaceBrowserApp::default();
    let ctx = egui::Context::default();
    let viewport = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 900.0));

    // Initially left tab bar is off, 1 tab open
    assert!(!app.show_left_tab_bar);
    assert_eq!(app.tabs.len(), 1);

    // 1. Enable Left Tab Bar and render frames
    app.show_left_tab_bar = true;
    let mut last_out = None;
    for i in 0..3 {
        let raw_in = egui::RawInput {
            screen_rect: Some(viewport),
            time: Some(i as f64 * 0.016),
            ..Default::default()
        };
        last_out = Some(ctx.run(raw_in, |ctx| {
            app.render_ui(ctx, None);
        }));
    }
    let out = last_out.expect("frame output");
    let texts = collect_texts_from_output(&out.shapes);
    assert!(
        texts.iter().any(|(t, _)| t.contains("Tabs (1)")),
        "Expected '🗂 Tabs (1)' header on left tab bar! Texts: {:?}",
        texts
    );
    let plus_new_tab = texts
        .iter()
        .find(|(t, r)| r.left() < 240.0 && (t == "+" || t.contains("+ New Tab")))
        .expect("Expected '+' / '+ New Tab' button on left tab bar");

    // 2. Click '+' on the left tab bar to create a new tab
    click_at(&ctx, &mut app, viewport, plus_new_tab.1.center());
    assert_eq!(app.tabs.len(), 2);
    assert_eq!(app.active_tab_idx, 1);

    // 3. Open a link in a new tab (simulating right-click -> '➕ Open Link in New Tab')
    let new_idx = app.open_link_in_new_tab("space://conservatory.space");
    assert_eq!(new_idx, 2);
    assert_eq!(app.tabs.len(), 3);
    assert_eq!(app.active_tab_idx, 2);
    assert!(app.show_left_tab_bar);
    assert!(app.current_address().contains("conservatory.space"));

    // 4. Switch back to tab 0 (`space://home.space`) and verify its URL is preserved
    app.switch_to_tab(0);
    assert_eq!(app.active_tab_idx, 0);
    assert_eq!(app.current_address(), "space://home.space");

    // 5. Close tab 1 and verify tab count drops to 2
    app.close_tab(1);
    assert_eq!(app.tabs.len(), 2);
}

#[test]
fn test_space_page_right_click_preserves_text_selection_and_shows_single_menu() {
    let mut app = SpaceBrowserApp::default();
    let ctx = egui::Context::default();
    let viewport = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 900.0));

    // Render initial frames to locate the page heading label ("Internet 2 — Where Only Space Is The Limit")
    let mut last_out = None;
    for i in 0..3 {
        let raw_in = egui::RawInput {
            screen_rect: Some(viewport),
            time: Some(i as f64 * 0.016),
            ..Default::default()
        };
        last_out = Some(ctx.run(raw_in, |ctx| {
            app.render_ui(ctx, None);
        }));
    }
    let out = last_out.expect("frame output");
    let texts = collect_texts_from_output(&out.shapes);
    let title_label = texts
        .iter()
        .find(|(t, _)| {
            t.to_ascii_lowercase()
                .contains("internet 2 — where only space is the limit")
        })
        .expect("Expected page title label on home.space");

    let start_pos = Pos2::new(title_label.1.left() + 1.0, title_label.1.center().y);
    let end_pos = Pos2::new(title_label.1.left() + 180.0, title_label.1.center().y);

    // 1. Left-click and drag across the label to select text
    let _ = ctx.run(
        egui::RawInput {
            screen_rect: Some(viewport),
            events: vec![
                egui::Event::PointerMoved(start_pos),
                egui::Event::PointerButton {
                    pos: start_pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            ..Default::default()
        },
        |ctx| app.render_ui(ctx, None),
    );
    let _ = ctx.run(
        egui::RawInput {
            screen_rect: Some(viewport),
            events: vec![egui::Event::PointerMoved(end_pos)],
            ..Default::default()
        },
        |ctx| app.render_ui(ctx, None),
    );
    let _ = ctx.run(
        egui::RawInput {
            screen_rect: Some(viewport),
            events: vec![egui::Event::PointerButton {
                pos: end_pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
            ..Default::default()
        },
        |ctx| app.render_ui(ctx, None),
    );

    assert!(
        egui::text_selection::LabelSelectionState::load(&ctx).has_selection(),
        "Expected active text selection after dragging across label!"
    );

    // 2. Right-click (`PointerButton::Secondary` press + release) on the selected label
    let _ = ctx.run(
        egui::RawInput {
            screen_rect: Some(viewport),
            events: vec![
                egui::Event::PointerMoved(end_pos),
                egui::Event::PointerButton {
                    pos: end_pos,
                    button: egui::PointerButton::Secondary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            ..Default::default()
        },
        |ctx| app.render_ui(ctx, None),
    );
    let _ = ctx.run(
        egui::RawInput {
            screen_rect: Some(viewport),
            events: vec![egui::Event::PointerButton {
                pos: end_pos,
                button: egui::PointerButton::Secondary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
            ..Default::default()
        },
        |ctx| app.render_ui(ctx, None),
    );
    // Run one post-sizing frame so `egui::Area` paints the context menu shapes
    let out_rc = ctx.run(
        egui::RawInput {
            screen_rect: Some(viewport),
            ..Default::default()
        },
        |ctx| app.render_ui(ctx, None),
    );

    // Selection MUST still be active after right-clicking and while the context menu is open!
    assert!(
        egui::text_selection::LabelSelectionState::load(&ctx).has_selection(),
        "Right-clicking on .space page must NOT undo the active text selection!"
    );

    // Verify ONLY ONE context menu is shown (exactly 1 '📄 Copy' button on screen, never 2!)
    let rc_texts = collect_texts_from_output(&out_rc.shapes);
    let copy_buttons: Vec<_> = rc_texts
        .iter()
        .filter(|(t, _)| t.contains("📄 Copy"))
        .collect();
    assert_eq!(
        copy_buttons.len(),
        1,
        "Expected exactly 1 context menu ('📄 Copy'), got {}: {:?}",
        copy_buttons.len(),
        copy_buttons
    );

    // 3. Click '📄 Copy' in the context menu and verify the selected text goes into the clipboard!
    let copy_pos = copy_buttons[0].1.center();
    click_at(&ctx, &mut app, viewport, copy_pos);
    let out_copy = ctx.run(
        egui::RawInput {
            screen_rect: Some(viewport),
            ..Default::default()
        },
        |ctx| app.render_ui(ctx, None),
    );
    assert!(
        out_copy.platform_output.copied_text.contains("Internet 2"),
        "Expected copied_text to contain selected substring 'Internet 2', got {:?}",
        out_copy.platform_output.copied_text
    );

    // 4. Verify embedded app icon decodes non-empty 512x512 RGBA icon data for window/minimized taskbar
    let icon = space_browser::embedded_app_icon();
    assert_eq!(icon.width, 512);
    assert_eq!(icon.height, 512);
    assert_eq!(icon.rgba.len(), 512 * 512 * 4);
}

#[test]
fn test_gallery_item_typography_controls_and_live_before_after_split_slider() {
    let sml = r##"space "Split & Typography Test" (hide_title_banner: true) {
    grid (columns: 12, gap: 16px) {
        gallery "Deep Space Observatory" (span: 12, columns: 3) {
            item "Before / After Stardust Dissolve" (mode: split_compare) {
                before: "media/internet2_hero.jpg"
                after: "media/galaxy_pure_1080p.jpg"
                caption: "Drag the interactive GPU split slider left & right!"
            }
            item "Crimson & Sapphire Emission Nebula" (src: "media/nebula.jpeg") {
                caption: "Multi-spectral stellar nursery plate."
            }
        }
    }
}"##;

    let ctx = egui::Context::default();
    space_browser::fonts::install_standard_fonts(&ctx);
    let vp = Rect::from_min_size(Pos2::ZERO, Vec2::new(1440.0, 900.0));

    // 1. Verify inside SpaceIDE that changing `size`, `indent`, and `margin_y` on a gallery `<item>`
    //    visibly shifts and resizes the item's title & caption on the visual canvas!
    let mut ide = SpaceIdeWorkspace::from_sml_source(sml.to_string(), None);
    ide.show_code_panel = true;
    // Select `item "Crimson & Sapphire Emission Nebula"` at path [0, 0, 1]
    ide.selected_path = Some(vec![0, 0, 1]);

    let mut out_initial = None;
    for step in 0..4 {
        if step > 0 {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        out_initial = Some(ctx.run(
            egui::RawInput {
                screen_rect: Some(vp),
                time: Some(step as f64 * 0.02),
                ..Default::default()
            },
            |ctx| {
                let _ = ide.render_ui(ctx, false);
            },
        ));
    }
    let texts_before = collect_texts_from_output(&out_initial.unwrap().shapes);
    let r_title_before = texts_before
        .iter()
        .find(|(t, r)| r.top() > 120.0 && r.left() < 950.0 && t.contains("Crimson & Sapphire Emission Nebula"))
        .expect("Initial item title in SpaceIDE")
        .1;

    // Apply `size: 20px`, `indent: 24px`, and `margin_y: 12px` via SpaceIDE controls
    assert!(ide.set_selected_font_size(20.0));
    assert!(ide.adjust_selected_indent(24.0));
    assert!(ide.adjust_selected_spacing(12.0));

    let out_after = ctx.run(
        egui::RawInput {
            screen_rect: Some(vp),
            time: Some(0.2),
            ..Default::default()
        },
        |ctx| {
            let _ = ide.render_ui(ctx, false);
        },
    );
    let texts_after = collect_texts_from_output(&out_after.shapes);
    let r_title_after = texts_after
        .iter()
        .find(|(t, r)| r.top() > 120.0 && r.left() < 950.0 && t.contains("Crimson & Sapphire Emission Nebula"))
        .expect("Updated item title in SpaceIDE")
        .1;

    assert!(
        r_title_after.height() > r_title_before.height() + 3.0,
        "Expected gallery item title height to grow when Font is changed to 20px! before={:?}, after={:?}",
        r_title_before,
        r_title_after
    );
    assert!(
        (r_title_after.left() - r_title_before.left() - 24.0).abs() < 3.0,
        "Expected gallery item title to indent right by 24px! before={:?}, after={:?}",
        r_title_before,
        r_title_after
    );
    assert!(
        r_title_after.top() > r_title_before.top() + 4.0,
        "Expected gallery item title vertical spacing to increase when margin_y is set! before={:?}, after={:?}",
        r_title_before,
        r_title_after
    );

    // 2. Verify the Before/After split slider paints BOTH `before` and `after` textures split at `compare_slider`
    //    in both SpaceIDE and SpaceBrowser, and updates the split boundary when `compare_slider` moves!
    ide.compare_slider = 0.25;
    let out_ide_25 = ctx.run(
        egui::RawInput {
            screen_rect: Some(vp),
            time: Some(0.3),
            ..Default::default()
        },
        |ctx| {
            let _ = ide.render_ui(ctx, false);
        },
    );
    let mut meshes_25 = Vec::new();
    for cs in &out_ide_25.shapes {
        collect_mesh_rects(&cs.shape, &mut meshes_25);
    }

    ide.compare_slider = 0.75;
    let out_ide_75 = ctx.run(
        egui::RawInput {
            screen_rect: Some(vp),
            time: Some(0.4),
            ..Default::default()
        },
        |ctx| {
            let _ = ide.render_ui(ctx, false);
        },
    );
    let mut meshes_75 = Vec::new();
    for cs in &out_ide_75.shapes {
        collect_mesh_rects(&cs.shape, &mut meshes_75);
    }
    assert_ne!(
        meshes_25, meshes_75,
        "Moving compare_slider from 0.25 to 0.75 must change the painted before/after split texture rects in SpaceIDE!"
    );

    // Also verify in SpaceBrowserApp
    let mut app = SpaceBrowserApp::default();
    app.load_sml_document(ide.raw_sml.clone(), "space://test.space");
    app.compare_slider = 0.25;
    let b_out_25 = render_steady(&ctx, &mut app, vp);
    let mut b_meshes_25 = Vec::new();
    for cs in &b_out_25.shapes {
        collect_mesh_rects(&cs.shape, &mut b_meshes_25);
    }
    app.compare_slider = 0.75;
    let b_out_75 = render_steady(&ctx, &mut app, vp);
    let mut b_meshes_75 = Vec::new();
    for cs in &b_out_75.shapes {
        collect_mesh_rects(&cs.shape, &mut b_meshes_75);
    }
    assert_ne!(
        b_meshes_25, b_meshes_75,
        "Moving compare_slider from 0.25 to 0.75 must change the painted before/after split texture rects in SpaceBrowser!"
    );
}

#[test]
fn test_spacebar_in_headline_status_button_colors_fonts_table_sql_parity_and_picture_insert() {
    // 1. Verify spacebar (trailing & interior spaces) is preserved in `headline`, `status`, `caption`, etc.
    //    across `set_prop_clean` -> `to_sml_string` -> `SmlParser::parse_document` -> `raw_prop_clean`!
    let mut node = space_browser::parser::SmlNode {
        kind: "panel".into(),
        title: Some("Test Panel ".into()),
        ..Default::default()
    };
    node.set_prop_clean("headline", "Architectural ");
    node.set_prop_clean("status", "Deterministic Layout ");
    let serialized = node.to_sml_string();
    let reparsed = SmlParser::new(&serialized)
        .parse_document()
        .expect("Serialized panel with trailing spaces must parse");
    assert_eq!(
        reparsed.raw_prop_clean("headline").as_deref(),
        Some("Architectural "),
        "Spacebar at end of headline must NOT be trimmed away on live AST roundtrip!"
    );
    assert_eq!(
        reparsed.raw_prop_clean("status").as_deref(),
        Some("Deterministic Layout "),
        "Spacebar at end of status must NOT be trimmed away on live AST roundtrip!"
    );

    // 2. Verify SpaceIDE renders `table` as a multi-column horizontal grid (Capability, Legacy Web, Space Code on the same row Y)
    //    and renders `sql_table` with the live 5-row default `space_studio_demo.sqlite` catalog!
    let mut ide = SpaceIdeWorkspace::default();
    let ctx = egui::Context::default();
    space_browser::fonts::install_standard_fonts(&ctx);
    let vp = Rect::from_min_size(Pos2::ZERO, Vec2::new(1460.0, 3200.0));
    let out = ctx.run(
        egui::RawInput {
            screen_rect: Some(vp),
            time: Some(0.1),
            ..Default::default()
        },
        |ctx| {
            let _ = ide.render_ui(ctx, false);
        },
    );
    let texts = collect_texts_from_output(&out.shapes);

    let r_cap = texts
        .iter()
        .find(|(t, r)| r.left() < 950.0 && t == "Capability")
        .expect("Table header 'Capability' must render on SpaceIDE canvas")
        .1;
    let r_leg = texts
        .iter()
        .find(|(t, r)| r.left() < 950.0 && t == "Legacy Web")
        .expect("Table header 'Legacy Web' must render on SpaceIDE canvas")
        .1;
    let r_spc = texts
        .iter()
        .find(|(t, r)| r.left() < 950.0 && t == "Space Code (.space)")
        .expect("Table header 'Space Code (.space)' must render on SpaceIDE canvas")
        .1;
    assert!(
        (r_cap.top() - r_leg.top()).abs() < 4.0 && (r_leg.top() - r_spc.top()).abs() < 4.0,
        "Table headers in SpaceIDE must be on the same horizontal row, not stacked vertically! cap={:?}, leg={:?}, spc={:?}",
        r_cap,
        r_leg,
        r_spc
    );
    assert!(
        r_leg.left() > r_cap.right() && r_spc.left() > r_leg.right(),
        "Table columns in SpaceIDE must be positioned side-by-side horizontally! cap={:?}, leg={:?}, spc={:?}",
        r_cap,
        r_leg,
        r_spc
    );

    // Verify `sql_table` in SpaceIDE renders the live seeded SQLite rows (`Amber Synthesizer MkII`)
    assert!(
        texts
            .iter()
            .any(|(t, r)| r.left() < 950.0 && t.contains("Amber Synthesizer MkII")),
        "Expected SpaceIDE sql_table to auto-connect & render 'Amber Synthesizer MkII' from space_studio_demo.sqlite!"
    );

    // 3. Verify font family change and button colors (`color`, `hover_color`, `active_color`)
    ide.selected_path = Some(vec![2, 0]);
    assert!(ide.set_selected_font_family("georgia"));
    assert!(ide.raw_sml.contains("font: georgia") || ide.raw_sml.contains("font: \"georgia\""));
    assert!(ide.set_theme_font_family("font_body", "verdana"));
    assert_eq!(ide.theme.font_body, "verdana");

    // 4. Verify right-click picture insertion via `insert_picture_at_path`
    assert!(ide.insert_picture_at_path(&[2, 0], true, "media/frozen-world.jpeg"));
    assert!(ide.raw_sml.contains("media/frozen-world.jpeg"));
}

#[test]
fn test_custom_home_and_spacepages_menu_native_print_background_close_inspector_stability_zen_templates_and_inline_card_heading_editing(
) {
    use space_browser::chrome_style::BrowserChromeStyle;
    use space_browser::zen_templates::build_zen_starter_templates;

    // 1. Custom Home URL & SpacePages toggle persistence + effective URL resolution
    let mut style = BrowserChromeStyle::default();
    assert_eq!(style.effective_home_url(), "space://home.space");
    assert_eq!(style.effective_spacepages_url(), "space://spacelist.space");

    style.custom_home_url = "https://www.google.com".to_string();
    style.use_custom_spacepages = true;
    style.custom_spacepages_url = "space://anne.local/index.space".to_string();
    assert_eq!(style.effective_home_url(), "https://www.google.com");
    assert_eq!(
        style.effective_spacepages_url(),
        "space://anne.local/index.space"
    );

    let json = style.to_json_pretty();
    let parsed_style = BrowserChromeStyle::from_json(&json).expect("parse custom home/spacepages json");
    assert_eq!(parsed_style.custom_home_url, "https://www.google.com");
    assert!(parsed_style.use_custom_spacepages);
    assert_eq!(
        parsed_style.custom_spacepages_url,
        "space://anne.local/index.space"
    );

    // 2. Navigating to Google closes `home.space` in the background (unloads raw_sml/ast, stops audio & video)
    let mut app = SpaceBrowserApp::default();
    assert!(!app.is_background_space_page_closed());
    app.navigate_to("https://www.google.com");
    assert!(app.is_web_url_mode());
    assert!(
        app.is_background_space_page_closed(),
        "home.space must be completely closed in the background when loading Google!"
    );

    // 3. Built-in Native Print Studio opens inside SpaceBrowser without launching an external browser
    app.navigate_to("space://home.space");
    assert!(!app.print_studio.open);
    app.print_current_page();
    assert!(
        app.print_studio.open,
        "print_current_page() must open the built-in SpaceBrowser Native Print Studio window!"
    );
    assert!(
        app.print_studio
            .preview_text
            .contains("WHERE ONLY SPACE IS THE LIMIT")
            || app.print_studio.doc_title.contains("Internet 2"),
        "Print Studio must populate the live document preview!"
    );

    // 4. Zen Picture Studio now includes 10 starter templates (5 original + 5 new design techniques), all valid SML
    let templates = build_zen_starter_templates();
    assert_eq!(
        templates.len(),
        10,
        "Expected 10 Zen Picture Studio templates (5 original + 5 new design techniques)"
    );
    for tpl in &templates {
        let parsed = SmlParser::new(&tpl.sml).parse_document();
        assert!(
            parsed.is_ok(),
            "Zen template '{}' failed to parse as valid SML: {:?}",
            tpl.name,
            parsed.err()
        );
    }

    // 5. SpaceIDE: Floating Element & Inline Text Inspector occlusion guard prevents background canvas clicks from closing it
    let sample_sml = r#"space "Inline Card & Heading Edit Test" {
        grid (columns: 12, gap: 16px) {
            h1 "Editable Main Heading" (span: 12)
            card "Editable Feature Card" (span: 8) {
                headline: "Editable Card Headline"
                status: "Editable Card Status"
                "First editable card paragraph of length."
            }
        }
    }"#;
    let mut ide = SpaceIdeWorkspace::from_sml_source(sample_sml.to_string(), None);
    ide.selected_path = Some(vec![0, 1]); // select the `card`
    ide.show_inspector_popup = true;

    let ctx = egui::Context::default();
    space_browser::fonts::install_standard_fonts(&ctx);
    let vp = Rect::from_min_size(Pos2::ZERO, Vec2::new(1400.0, 900.0));
    let _ = ctx.run(
        egui::RawInput {
            screen_rect: Some(vp),
            time: Some(0.1),
            ..Default::default()
        },
        |ctx| {
            let _ = ide.render_ui(ctx, false);
        },
    );
    let insp_rect = ide
        .inspector_popup_rect
        .expect("Inspector popup rect must be recorded when show_inspector_popup is true");
    assert!(
        ide.is_pointer_occluded_by_floating_ui(&ctx, insp_rect.center()),
        "Pointer inside floating Element & Inline Text Inspector must be marked occluded so canvas boxes underneath never steal selection!"
    );
    // Simulate clicking inside the floating Inspector window
    let click_pos = insp_rect.center();
    let _ = ctx.run(
        egui::RawInput {
            screen_rect: Some(vp),
            time: Some(0.2),
            events: vec![
                egui::Event::PointerMoved(click_pos),
                egui::Event::PointerButton {
                    pos: click_pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
                egui::Event::PointerButton {
                    pos: click_pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            ..Default::default()
        },
        |ctx| {
            let _ = ide.render_ui(ctx, false);
        },
    );
    assert!(
        ide.show_inspector_popup,
        "Element & Inline Text Inspector must remain open when clicking inside it!"
    );
    assert_eq!(
        ide.selected_path,
        Some(vec![0, 1]),
        "Selected path must remain on the inspected card when clicking inside the floating Inspector!"
    );
}

#[test]
fn test_home_space_interactive_mapped_starship_bridge_and_hotspots() {
    let mut app = SpaceBrowserApp::default();
    assert!(
        app.has_valid_ast(),
        "Redesigned home.space with image_map and hotspot tags must parse cleanly"
    );

    let ctx = egui::Context::default();
    let viewport = Rect::from_min_size(Pos2::ZERO, Vec2::new(1460.0, 4600.0));
    let out = render_steady(&ctx, &mut app, viewport);
    let texts = collect_texts_from_output(&out.shapes);

    // 1. Verify mapped areas default to TRANSPARENT (`show_bridge_map_areas == "false"`), so badge overlays
    //    like "AUDIO BUS" or "SQLITE LIVE" are NOT drawn over the artwork until "🎯 Display Mapped Areas" is clicked!
    assert_eq!(app.state_value("show_bridge_map_areas"), Some("false"));
    assert!(
        texts
            .iter()
            .any(|(t, _)| t.contains("🎯 Display Mapped Areas")),
        "Expected '🎯 Display Mapped Areas' toggle button on the Starship Bridge image_map!"
    );
    assert!(
        !texts.iter().any(|(t, _)| t == "AUDIO BUS"),
        "Mapped area badge overlays must default to transparent/hidden until '🎯 Display Mapped Areas' is toggled!"
    );

    // Click "🎯 Display Mapped Areas" button -> all 8 mapped HUD area overlays & badges become visible!
    let toggle_btn_rect = texts
        .iter()
        .find(|(t, _)| t.contains("🎯 Display Mapped Areas"))
        .expect("Expected '🎯 Display Mapped Areas' button")
        .1;
    click_at(&ctx, &mut app, viewport, toggle_btn_rect.center());
    let out_shown = render_steady(&ctx, &mut app, viewport);
    let texts = collect_texts_from_output(&out_shown.shapes);
    assert_eq!(app.state_value("show_bridge_map_areas"), Some("true"));
    assert!(
        texts
            .iter()
            .any(|(t, _)| t.contains("👁 Hide Mapped Areas")),
        "After clicking Display Mapped Areas, button should read '👁 Hide Mapped Areas'"
    );

    for expected in [
        "INTERACTIVE STARSHIP BRIDGE COMMAND DECK",
        "AUDIO BUS",
        "SML vs HTML",
        "@STATE HUD",
        "SQLITE LIVE",
        "GPU CINEMA",
        "WARP 98%",
        "OBSERVATORY",
        "WEBRING & LOG",
        "MAPPED HUD (8 ZONES)",
    ] {
        let exp_low = expected.to_ascii_lowercase();
        assert!(
            texts
                .iter()
                .any(|(t, _)| t.to_ascii_lowercase().contains(&exp_low)),
            "Expected redesigned home.space to render mapped bridge zone {:?} when Display Mapped Areas is active, got texts: {:?}",
            expected,
            texts.iter().map(|(t, _)| t.as_str()).collect::<Vec<_>>()
        );
    }

    // 2. Click the "WARP 98%" hotspot or quick-jump pill -> verify it mutates `@state.warp_drive` to "98",
    //    `@state.live_font` to "impact", and updates `@state.bridge_hud`!
    let warp_rect = texts
        .iter()
        .find(|(t, _)| t.contains("WARP 98%") || t.contains("Warp Field Dials"))
        .expect("Expected WARP 98% hotspot badge or legend button")
        .1;
    click_at(&ctx, &mut app, viewport, warp_rect.center());
    let _ = render_steady(&ctx, &mut app, viewport);
    assert_eq!(
        app.state_value("warp_drive"),
        Some("98"),
        "Clicking the Starship Bridge Warp Dials hotspot must update @state.warp_drive to 98!"
    );
    assert_eq!(
        app.state_value("live_font"),
        Some("impact"),
        "Clicking the Starship Bridge Warp Dials hotspot must update @state.live_font to impact!"
    );
    assert!(
        app.state_value("bridge_hud")
            .unwrap_or("")
            .contains("Warp Field Dials"),
        "Clicking a mapped hotspot must update @state.bridge_hud with the activated zone!"
    );

    // 2b. Verify navigating from the Starship Bridge Command Deck to each dedicated section page
    //     (`cinema.space`, `stardust.space`, `code.space`, `ide-guide.space`, `webring.space`)
    //     loads its top menu, timed multi-image banner, and section content cleanly!
    let find_text_rect = |shapes: &[egui::epaint::ClippedShape], needle: &str| -> Option<Rect> {
        let low = needle.to_ascii_lowercase();
        collect_texts_from_output(shapes)
            .into_iter()
            .find(|(t, _)| t.to_ascii_lowercase().contains(&low))
            .map(|(_, r)| r)
    };
    let laptop_vp = Rect::from_min_size(Pos2::ZERO, Vec2::new(1360.0, 960.0));
    for (page_url, expected_heading) in [
        (
            "space://internet2.space/cinema.space",
            "Galaxy Rotating & Text Disintegrating",
        ),
        (
            "space://internet2.space/stardust.space",
            "Interactive GPU Texture Lab",
        ),
        (
            "space://internet2.space/code.space",
            "Zero-JavaScript Reactive @state Control Deck",
        ),
        (
            "space://internet2.space/ide-guide.space",
            "1. Top Menu Bars & Turning Off the Default Header",
        ),
        (
            "space://internet2.space/webring.space",
            "Explore the Internet 2 Spatial Webring",
        ),
    ] {
        app.navigate_to(page_url);
        let out_nav = render_steady(&ctx, &mut app, laptop_vp);
        let target_rect = find_text_rect(&out_nav.shapes, expected_heading).unwrap_or_else(|| {
            panic!(
                "Navigating to {} must render {:?} inside the viewport!",
                page_url, expected_heading
            )
        });
        assert!(
            target_rect.top() >= 40.0 && target_rect.top() <= 780.0,
            "Navigating to {} must position {:?} inside the visible viewport, got top={}",
            page_url,
            expected_heading,
            target_rect.top()
        );
    }

    // 3. Also verify SpaceIDE renders `image_map` and its `hotspot` children on the visual canvas
    let mut ide = SpaceIdeWorkspace::default();
    let ide_ctx = egui::Context::default();
    space_browser::fonts::install_standard_fonts(&ide_ctx);
    let ide_vp = Rect::from_min_size(Pos2::ZERO, Vec2::new(1460.0, 5200.0));
    let ide_out = ide_ctx.run(
        egui::RawInput {
            screen_rect: Some(ide_vp),
            time: Some(0.1),
            ..Default::default()
        },
        |ctx| {
            let _ = ide.render_ui(ctx, false);
        },
    );
    let ide_texts = collect_texts_from_output(&ide_out.shapes);
    assert!(
        ide_texts
            .iter()
            .any(|(t, r)| r.left() < 950.0 && t.contains("AUDIO BUS")),
        "SpaceIDE canvas must render image_map hotspot badges!"
    );
    assert!(
        ide_texts
            .iter()
            .any(|(t, r)| r.left() < 950.0 && t.contains("WARP 98%")),
        "SpaceIDE canvas must render WARP 98% hotspot badge!"
    );
}

#[test]
fn test_ide_magnetic_vertical_row_snap_across_all_panel_kinds() {
    use space_browser::zen_templates::build_zen_starter_templates;

    // Load Demo 10 (Tactile Broadside Press & Lyric Manuscript Folio) which has two 6-column cards side-by-side
    // where Card I (with blockquote) and Card II (with picture + details) naturally have different heights!
    let templates = build_zen_starter_templates();
    let demo10 = templates
        .iter()
        .find(|t| t.id == "tactile_broadside_manuscript")
        .expect("Expected Demo 10 tactile_broadside_manuscript template");

    let mut ide = SpaceIdeWorkspace::from_sml_source(demo10.sml.clone(), None);
    let ctx = egui::Context::default();
    space_browser::fonts::install_standard_fonts(&ctx);
    let vp = Rect::from_min_size(Pos2::ZERO, Vec2::new(1460.0, 1400.0));

    // Render 2 initial passes so textures & rect heights are measured in `prev_frame_rects`
    for pass in 0..2 {
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(vp),
                time: Some(0.1 + pass as f64 * 0.05),
                ..Default::default()
            },
            |ctx| {
                let _ = ide.render_ui(ctx, false);
            },
        );
    }

    // Activate `snap_all_rows_vertical_heights()` (or `snap_row_vertical_heights_at_path`)
    assert!(
        ide.snap_all_rows_vertical_heights(),
        "snap_all_rows_vertical_heights must snap the two side-by-side Movement cards in Demo 10!"
    );
    assert!(
        ide.raw_sml.contains("snap_vertical: true") || ide.raw_sml.contains("snap_vertical: \"true\""),
        "Snapped SML must persist snap_vertical: true so Browser and IDE stay synchronized!"
    );
    assert!(
        !ide.raw_sml.contains("min_height:"),
        "Snapped SML must rely on dynamic snap_vertical: true rather than baking SpaceIDE grip-header min_height!"
    );

    // Run 2 more passes so dynamic row auto-snap settles to the exact tallest sibling height
    for pass in 0..2 {
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(vp),
                time: Some(0.3 + pass as f64 * 0.05),
                ..Default::default()
            },
            |ctx| {
                let _ = ide.render_ui(ctx, false);
            },
        );
    }

    // Find the two side-by-side 6-column cards inside the inner grid (`[1, 1, 0]` and `[1, 1, 1]`)
    let r_left = ide
        .prev_frame_rects
        .iter()
        .find(|(p, _)| p == &[1, 1, 0])
        .expect("Left 6-col card rect [1, 1, 0]")
        .1;
    let r_right = ide
        .prev_frame_rects
        .iter()
        .find(|(p, _)| p == &[1, 1, 1])
        .expect("Right 6-col card rect [1, 1, 1]")
        .1;
    assert!(
        (r_left.bottom() - r_right.bottom()).abs() <= 2.5,
        "After magnetic vertical row snap, Left and Right cards must align flush at their bottom edges! left={:?}, right={:?}",
        r_left,
        r_right
    );

    // Also verify mixed panel kinds (`deck` + `panel` + `sql_table`) snap cleanly in SpaceBrowser as well!
    let mixed_sml = r#"space "Mixed Panel Snap Test" {
        grid (columns: 12, gap: 16px) {
            deck "Short Audio Deck" (span: 4, snap_vertical: true) {
                track "01. Stem" (duration: "01:00")
            }
            panel "Tall Multi-Paragraph Panel" (span: 4, snap_vertical: true) {
                headline: "Tall Center Panel"
                "Paragraph one with plenty of vertical height."
                "Paragraph two extending further down the column."
                "Paragraph three past the bottom of the adjacent audio deck."
                "Paragraph four ensuring a clear height difference before snapping."
            }
            sql_table "Catalog Table" (span: 4, snap_vertical: true, driver: "sqlite") {
                query: "SELECT id, name FROM studio_catalog ORDER BY id LIMIT 2;"
            }
        }
    }"#;
    let mut mixed_ide = SpaceIdeWorkspace::from_sml_source(mixed_sml.to_string(), None);
    for pass in 0..3 {
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(vp),
                time: Some(0.6 + pass as f64 * 0.05),
                ..Default::default()
            },
            |ctx| {
                let _ = mixed_ide.render_ui(ctx, false);
            },
        );
    }
    let m0 = mixed_ide
        .prev_frame_rects
        .iter()
        .find(|(p, _)| p == &[0, 0])
        .expect("deck rect")
        .1;
    let m1 = mixed_ide
        .prev_frame_rects
        .iter()
        .find(|(p, _)| p == &[0, 1])
        .expect("panel rect")
        .1;
    let m2 = mixed_ide
        .prev_frame_rects
        .iter()
        .find(|(p, _)| p == &[0, 2])
        .expect("sql_table rect")
        .1;
    assert!(
        (m0.height() - m1.height()).abs() <= 3.0 && (m2.height() - m1.height()).abs() <= 3.0,
        "All panel kinds (deck, panel, sql_table) with snap_vertical: true must match vertical height! deck={:?}, panel={:?}, sql_table={:?}",
        m0,
        m1,
        m2
    );

    // Verify the exact SML from the user's screenshot (with `min_height: 388px` on Card I)
    // equalizes both cards cleanly without feedback growth and renders headline/status in SpaceBrowser!
    let screenshot_sml = r#"space "Northern Broadside Press & Lyric Study" (version: "0.9.0", author: "Edit Me", hide_title_banner: true) {
        @theme {
            mode: light
            background: #efe8d8
            surface: rgba(251, 247, 238, 0.96)
            accent: #9a3412
            border: rgba(154, 52, 18, 0.28)
            text_primary: #1c1917
            text_muted: #57534e
            font_heading: palatino
            font_body: georgia
            font_mono: courier
        }
        card "FOLIO BROADSIDE NO. IV — AUTUMN LIBRETTO" (span: 12, position: center, max_width: 920px, lock_middle: true, padding: 28px) {
            banner "" (radius: 10px, src: "media/Woman_writing_lyrics_on_paper_af3b4e70.jpg", dim: 0.0, full_resolution: true) {}
            grid (columns: 12, gap: 11px) {
                card "I. First Movement — The Handwritten Score" (span: 6, min_height: 388px, border_left_color: #9a3412, border_left_width: 4px, padding: 22px) {
                    headline: "Classical Book Typography"
                    status: "Palatino Headings • Georgia Body"
                    "Long before glowing screens, broadside presses paired engraved woodcuts with generous margins and warm cotton paper."
                    "Click directly on this paragraph or heading on the SpaceIDE visual canvas to compose your own poetry, lyrics, or essay in place."
                    blockquote (cite: "Folio Press — Manuscript Note") {
                        "When typography breathes on warm parchment, the reader slows down to savour every line."
                    }
                }
                card "II. Second Movement — Illuminated Plates" (span: 6, padding: 22px) {
                    headline: "Tactile Paper & Ink"
                    status: "Archival Plate Pairing"
                    image "Handwritten Space Code on Paper" (src: "media/space-code-on-paper.jpeg", radius: 8px, full_resolution: true)
                    details "Read Printer's Colophon & Archival Notes (Click to Expand)" {
                        "Set in Palatino and Georgia on warm #efe8d8 broadside stock."
                    }
                }
            }
        }
    }"#;
    let mut ss_ide = SpaceIdeWorkspace::from_sml_source(screenshot_sml.to_string(), None);
    for pass in 0..4 {
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(vp),
                time: Some(1.0 + pass as f64 * 0.05),
                ..Default::default()
            },
            |ctx| {
                let _ = ss_ide.render_ui(ctx, false);
            },
        );
    }
    let s_left = ss_ide
        .prev_frame_rects
        .iter()
        .find(|(p, _)| p == &[1, 1, 0])
        .expect("Left card")
        .1;
    let s_right = ss_ide
        .prev_frame_rects
        .iter()
        .find(|(p, _)| p == &[1, 1, 1])
        .expect("Right card")
        .1;
    assert!(
        (s_left.bottom() - s_right.bottom()).abs() <= 0.5,
        "Legacy single-card min_height: 388px row must equalize both cards to within <= 0.5px! left={:?}, right={:?}",
        s_left,
        s_right
    );

    // Also render in SpaceBrowserApp and verify the two cards' rounded rects align to <= 0.5px!
    let mut app = SpaceBrowserApp::default();
    app.load_sml_document(screenshot_sml.to_string(), "space://broadside.space");
    let browser_ctx = egui::Context::default();
    let out = render_steady(&browser_ctx, &mut app, vp);
    let mut card_rects = Vec::new();
    for cs in &out.shapes {
        collect_rounded_rects(&cs.shape, &mut card_rects);
    }
    let movement_cards: Vec<Rect> = card_rects
        .into_iter()
        .map(|(r, _, _)| r)
        .filter(|r| (r.width() - 426.5).abs() < 20.0 && r.height() > 240.0)
        .collect();
    assert!(
        movement_cards.len() >= 2,
        "Expected 2 movement cards in SpaceBrowser output, found: {:?}",
        movement_cards
    );
    assert!(
        (movement_cards[0].bottom() - movement_cards[1].bottom()).abs() <= 0.5,
        "SpaceBrowser movement cards must align at the bottom to within <= 0.5px! c0={:?}, c1={:?}",
        movement_cards[0],
        movement_cards[1]
    );
}

#[test]
fn test_gallery_picture_size_and_aspect_ratio_lock() {
    use space_browser::ide::SpaceIdeWorkspace;
    use space_browser::parser::{
        compute_gallery_item_picture_size, parse_aspect_ratio_str, SmlParser,
    };

    // 1. Verify aspect ratio parser handles 3-4, 16-8, 16-9, 4-3, 1-1, 21-9, native, and free
    assert!((parse_aspect_ratio_str("3-4", None).unwrap() - 0.75).abs() < 0.001);
    assert!((parse_aspect_ratio_str("3:4", None).unwrap() - 0.75).abs() < 0.001);
    assert!((parse_aspect_ratio_str("16-8", None).unwrap() - 2.0).abs() < 0.001);
    assert!((parse_aspect_ratio_str("16:8", None).unwrap() - 2.0).abs() < 0.001);
    assert!((parse_aspect_ratio_str("16-9", None).unwrap() - (16.0 / 9.0)).abs() < 0.001);
    assert!((parse_aspect_ratio_str("4-3", None).unwrap() - (4.0 / 3.0)).abs() < 0.001);
    assert!((parse_aspect_ratio_str("1-1", None).unwrap() - 1.0).abs() < 0.001);
    assert!((parse_aspect_ratio_str("native", Some(1.5)).unwrap() - 1.5).abs() < 0.001);
    assert!(parse_aspect_ratio_str("free", Some(1.5)).is_none());

    // 2. Parse gallery with ratio: 3-4 and 16-8 and verify picture size & ratio lock
    let gal_sml = r#"space "Gallery Ratio Test" {
        grid (columns: 12, gap: 16px) {
            gallery "Portrait 3-4 Gallery" (span: 12, columns: 3, ratio: 3-4) {
                item "Full Column 3-4" {
                    src: "media/comet-2-suns.jpeg"
                }
                item "Scaled Height 3-4" (height: 200px) {
                    src: "media/frozen-world.jpeg"
                }
                item "Override Widescreen 16-8" (ratio: 16-8, width: 240px) {
                    src: "media/nebula.jpeg"
                }
            }
        }
    }"#;
    let mut parser = SmlParser::new(gal_sml);
    let doc = parser.parse_document().expect("gallery SML parses");
    let gal = &doc.children[0].children[0];
    let card_w = 320.0;

    // Item 0: inherits `ratio: 3-4` at full column width 320px -> 320 x 426.67 (ratio 0.75)
    let (w0, h0) = compute_gallery_item_picture_size(gal, &gal.children[0], card_w, 1.0, None);
    assert!((w0 - 320.0).abs() < 0.5);
    assert!(((w0 / h0) - 0.75).abs() < 0.01, "expected 3:4 ratio, got {w0}x{h0}");

    // Item 1: inherits `ratio: 3-4` with custom `height: 200px` -> 150 x 200 (ratio 0.75)
    let (w1, h1) = compute_gallery_item_picture_size(gal, &gal.children[1], card_w, 1.0, None);
    assert!((h1 - 200.0).abs() < 0.5);
    assert!((w1 - 150.0).abs() < 0.5);
    assert!(((w1 / h1) - 0.75).abs() < 0.01, "expected 3:4 ratio at h=200, got {w1}x{h1}");

    // Item 2: overrides `ratio: 16-8` with custom `width: 240px` -> 240 x 120 (ratio 2.0)
    let (w2, h2) = compute_gallery_item_picture_size(gal, &gal.children[2], card_w, 1.0, None);
    assert!((w2 - 240.0).abs() < 0.5);
    assert!((h2 - 120.0).abs() < 0.5);
    assert!(((w2 / h2) - 2.0).abs() < 0.01, "expected 16:8 ratio at w=240, got {w2}x{h2}");

    // 3. Render in SpaceIDE with gallery selected to exercise inspector controls
    let mut ide = SpaceIdeWorkspace::from_sml_source(gal_sml.to_string(), None);
    ide.selected_path = Some(vec![0, 0]);
    let ctx = egui::Context::default();
    let _ = space_browser::fonts::install_standard_fonts(&ctx);
    let vp = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::Vec2::new(1440.0, 900.0));
    let _ = ctx.run(
        egui::RawInput {
            screen_rect: Some(vp),
            time: Some(0.1),
            ..Default::default()
        },
        |ctx| {
            let _ = ide.render_ui(ctx, false);
        },
    );
}

#[test]
fn test_ide_top_menu_toggle_top_navbar_insertion_and_multi_image_timed_banner_slideshow() {
    use space_browser::ide::SpaceIdeWorkspace;
    use space_browser::parser::{
        collect_banner_slides, parse_banner_slide_interval_secs, SmlParser,
    };
    use space_browser::spaces::{
        PORTAL_ANNE_SML, PORTAL_CONSERVATORY_SML, PORTAL_PROG_RING_SML,
    };

    // 1. Verify SpaceIDE `toggle_hide_top_page_menu()`, `insert_top_menu_bar()`, and `insert_slideshow_banner()`
    let sample_sml = r#"space "Test Studio Site" (version: "0.9.0", author: "Anne Saxon") {
        @theme {
            mode: dark
            background: #090b10
            surface: rgba(18, 22, 32, 0.88)
            accent: #38bdf8
        }
        grid (columns: 12, gap: 16px) {
            panel "Main Feature" (span: 12) {
                "Welcome to our site."
            }
        }
    }"#;
    let mut ide = SpaceIdeWorkspace::from_sml_source(sample_sml.to_string(), None);
    let ctx = egui::Context::default();
    let _ = space_browser::fonts::install_standard_fonts(&ctx);
    let vp = Rect::from_min_size(Pos2::ZERO, Vec2::new(1440.0, 900.0));

    // Initially top menu is ON: page title ("Test Studio Site"), author ("by Anne Saxon"), and theme button render
    let mut app = SpaceBrowserApp::default();
    app.load_sml_document(ide.raw_sml.clone(), "space://test.space");
    let out_on = render_steady(&ctx, &mut app, vp);
    let texts_on = collect_texts_from_output(&out_on.shapes);
    assert!(
        texts_on.iter().any(|(t, _)| t.contains("Test Studio Site")),
        "When Top Menu is ON, page title must render at top of page"
    );
    assert!(
        texts_on.iter().any(|(t, _)| t.contains("by Anne Saxon")),
        "When Top Menu is ON, author must render at top of page"
    );
    assert!(
        texts_on.iter().any(|(t, _)| t.contains("🌙 Dark") || t.contains("☀ Light")),
        "When Top Menu is ON, Light/Dark theme toggle button must render at top of page"
    );

    // Click / invoke SpaceIDE button to turn OFF the top page menu
    assert!(ide.toggle_hide_top_page_menu());
    assert!(ide.raw_sml.contains("hide_title_banner: true"));
    assert!(ide.raw_sml.contains("hide_author: true"));
    assert!(ide.raw_sml.contains("hide_theme_icon: true"));

    app.load_sml_document(ide.raw_sml.clone(), "space://test.space");
    let out_off = render_steady(&ctx, &mut app, vp);
    let texts_off = collect_texts_from_output(&out_off.shapes);
    assert!(
        !texts_off.iter().any(|(t, _)| t.contains("by Anne Saxon")),
        "When Top Menu is OFF, author must NOT render at top of page!"
    );
    assert!(
        !texts_off.iter().any(|(t, _)| t.contains("🌙 Dark") || t.contains("☀ Light")),
        "When Top Menu is OFF, Light/Dark button must NOT render at top of page!"
    );

    // Insert a Top Navigation Menu Bar (`🧭 + Top Menu Bar`) and a Multi-Image Slideshow Banner (`+ Slideshow`)
    assert!(ide.insert_top_menu_bar());
    assert!(ide.raw_sml.contains("navbar \"Test Studio Site\""));
    assert!(ide.insert_slideshow_banner());
    assert!(ide.raw_sml.contains("images:"));
    assert!(ide.raw_sml.contains("interval: 4s"));

    // Verify SpaceIDE toolbar renders `🚫 Top Menu: OFF` / `🧭 + Top Menu Bar` / `Insert`
    let ide_ctx = egui::Context::default();
    let _ = space_browser::fonts::install_standard_fonts(&ide_ctx);
    let mut ide_out = None;
    for step in 0..3 {
        ide_out = Some(ide_ctx.run(
            egui::RawInput {
                screen_rect: Some(vp),
                time: Some(step as f64 * 0.05),
                ..Default::default()
            },
            |ctx| {
                let _ = ide.render_ui(ctx, false);
            },
        ));
    }
    let ide_out = ide_out.unwrap();
    let ide_texts = collect_texts_from_output(&ide_out.shapes);
    assert!(
        ide_texts.iter().any(|(t, _)| t.contains("Top Menu: OFF")),
        "SpaceIDE toolbar must display '🚫 Top Menu: OFF' button!"
    );
    assert!(
        ide_texts.iter().any(|(t, _)| t.contains("+ Top Menu Bar")),
        "SpaceIDE toolbar must display '🧭 + Top Menu Bar' button!"
    );
    assert!(
        ide_texts.iter().any(|(t, _)| t.contains("Insert")),
        "SpaceIDE toolbar must display the 'Insert' dropdown menu!"
    );
    // Verify 'Zen Pictures' is placed right next to 'New' in Row 1 of SpaceIDE's top toolbar
    let new_rect = ide_texts
        .iter()
        .find(|(t, r)| t == "New" && r.top() < 60.0)
        .map(|(_, r)| *r)
        .expect("Expected 'New' button in Row 1 of SpaceIDE toolbar");
    let zen_rect = ide_texts
        .iter()
        .find(|(t, r)| t.contains("Zen Pictures") && r.top() < 60.0)
        .map(|(_, r)| *r)
        .expect("Expected '🎨 Zen Pictures' button in Row 1 of SpaceIDE toolbar");
    assert!(
        zen_rect.left() > new_rect.left() && (zen_rect.left() - new_rect.right()).abs() < 40.0,
        "'Zen Pictures' ({:?}) must be placed immediately next to 'New' ({:?})!",
        zen_rect,
        new_rect
    );
    // Verify 'Open', 'Save', 'Save As', 'Sync', 'Recode HTML', 'Pop Out IDE', and 'Help' are removed from SpaceIDE's top toolbar
    for removed_top_btn in [
        "Open…",
        "Save As…",
        "🔄 Sync",
        "Pop Out IDE",
        "❓ Help",
    ] {
        assert!(
            !ide_texts
                .iter()
                .any(|(t, r)| r.top() < 80.0 && t.contains(removed_top_btn)),
            "{:?} must be removed from SpaceIDE's top toolbar (moved to Main Menu)!",
            removed_top_btn
        );
    }
    // By default `show_insert_toolbar_strip` is false (uncluttered top toolbar), and enabling it adds the `+ ...` strip
    assert!(!ide.show_insert_toolbar_strip);
    assert!(
        !ide_texts.iter().any(|(t, _)| t == "+ Panel"),
        "By default '+ Panel' should be inside the 'Insert' dropdown, not cluttering the top strip"
    );
    ide.show_insert_toolbar_strip = true;
    let mut ide_out_strip = None;
    for step in 0..2 {
        ide_out_strip = Some(ide_ctx.run(
            egui::RawInput {
                screen_rect: Some(vp),
                time: Some(0.2 + step as f64 * 0.05),
                ..Default::default()
            },
            |ctx| {
                let _ = ide.render_ui(ctx, false);
            },
        ));
    }
    let ide_texts_strip = collect_texts_from_output(&ide_out_strip.unwrap().shapes);
    for strip_btn in ["+ Panel", "+ Top Menu", "+ Banner", "+ Slideshow", "+ Gallery"] {
        assert!(
            ide_texts_strip.iter().any(|(t, _)| t == strip_btn),
            "When show_insert_toolbar_strip is enabled, {:?} must appear on the top toolbar strip!",
            strip_btn
        );
    }

    // Verify panels on the SpaceIDE visual canvas display ONLY the type of panel (e.g. "panel")
    // rather than cluttered ":: panel • span: 12/12 • align: left" text
    assert!(
        ide_texts.iter().any(|(t, r)| t == "panel" && r.top() > 80.0),
        "Expected panel header on SpaceIDE canvas to display just the panel type 'panel'"
    );
    assert!(
        !ide_texts.iter().any(|(t, _)| t.starts_with(":: ")),
        "Panel headers on the SpaceIDE canvas must not display cluttered ':: <kind> • span: ...' strings!"
    );

    // 2. Verify multi-image slideshow banner parsing & timed slide advancement
    let banner_doc = SmlParser::new(&ide.raw_sml)
        .parse_document()
        .expect("parse slideshow SML");
    let grid_node = banner_doc
        .children
        .iter()
        .find(|c| c.kind == "grid")
        .expect("grid node");
    let banner_node = grid_node
        .children
        .iter()
        .find(|c| c.kind == "banner")
        .expect("slideshow banner node");
    let slides = collect_banner_slides(banner_node);
    assert_eq!(
        slides,
        vec![
            "media/comet-2-suns.jpeg",
            "media/frozen-world.jpeg",
            "media/nebula.jpeg",
        ]
    );
    assert!((parse_banner_slide_interval_secs(banner_node) - 4.0).abs() < 0.01);

    // 3. Verify updated demo websites (`PORTAL_CONSERVATORY_SML`, `PORTAL_ANNE_SML`, `PORTAL_PROG_RING_SML`)
    //    parse cleanly, turn off the top page menu, render a top `<navbar>`, and include a multi-image timed `<banner>`!
    for (demo_name, demo_sml) in [
        ("PORTAL_CONSERVATORY_SML", PORTAL_CONSERVATORY_SML),
        ("PORTAL_ANNE_SML", PORTAL_ANNE_SML),
        ("PORTAL_PROG_RING_SML", PORTAL_PROG_RING_SML),
    ] {
        let doc = SmlParser::new(demo_sml)
            .parse_document()
            .unwrap_or_else(|e| panic!("{} failed to parse: {}", demo_name, e));
        assert!(
            doc.bool_prop("hide_title_banner", false),
            "{} must have top page menu turned off (hide_title_banner: true)",
            demo_name
        );
        assert!(
            doc.children.iter().any(|c| c.kind == "navbar"),
            "{} must have a top <navbar> menu bar",
            demo_name
        );

        let mut demo_app = SpaceBrowserApp::default();
        demo_app.load_sml_document(demo_sml.to_string(), "space://demo.space");
        // Render at t = 0.5s (slide 0) and t = 4.6s (slide 1) to verify timed slideshow transition
        for t_sec in [0.5_f64, 4.6_f64, 8.7_f64] {
            let out_t = ctx.run(
                egui::RawInput {
                    screen_rect: Some(vp),
                    time: Some(t_sec),
                    ..Default::default()
                },
                |ctx| {
                    demo_app.render_ui(ctx, None);
                },
            );
            let t_texts = collect_texts_from_output(&out_t.shapes);
            assert!(
                !t_texts.iter().any(|(t, _)| t.contains("🌙 Dark") || t.contains("☀ Light")),
                "{} must not render the Light/Dark top header button when hide_title_banner is true",
                demo_name
            );
            assert!(
                t_texts.iter().any(|(t, _)| t.contains("⏱")),
                "{} must render the multi-image slideshow timer HUD ('⏱')",
                demo_name
            );
        }
    }
}

#[test]
fn test_ide_ai_website_builder_and_embedded_coding_guide() {
    use space_browser::ai_builder::{scan_picture_directory, EMBEDDED_AI_SML_CODING_GUIDE};
    use space_browser::ide::SpaceIdeWorkspace;
    use space_browser::parser::SmlParser;

    // 1. Verify Embedded AI Coding Guide includes all SML v0.9 & SpaceIDE interface rules
    assert!(EMBEDDED_AI_SML_CODING_GUIDE.contains("hide_title_banner: true"));
    assert!(EMBEDDED_AI_SML_CODING_GUIDE.contains("navbar"));
    assert!(EMBEDDED_AI_SML_CODING_GUIDE.contains("images:"));
    assert!(EMBEDDED_AI_SML_CODING_GUIDE.contains("interval: 4s"));
    assert!(EMBEDDED_AI_SML_CODING_GUIDE.contains("snap_vertical: true"));
    assert!(EMBEDDED_AI_SML_CODING_GUIDE.contains("ratio: 4-3"));
    assert!(EMBEDDED_AI_SML_CODING_GUIDE.contains("IDE_CMD:"));

    // 2. Verify Picture Directory Scanner discovers images, animated GIFs, videos, and audio in `media/`
    let mut ide = SpaceIdeWorkspace::default();
    let media_inv = scan_picture_directory(&ide.base_dir, "media");
    assert!(
        media_inv.pictures.len() >= 10,
        "Expected picture scanner to find >= 10 images in media/, got {}",
        media_inv.pictures.len()
    );
    assert!(
        media_inv
            .gifs
            .iter()
            .any(|g| g.contains("html-to-space-code-animation.gif")),
        "Expected scanner to discover animated GIF in media/"
    );
    assert!(
        media_inv
            .videos
            .iter()
            .any(|v| v.contains("galaxy_rotating_1080p.mp4")),
        "Expected scanner to discover 1080p video in media/"
    );

    // 3. Verify SpaceIDE renders the `🤖 AI Builder` button in Row 1 and opens the AI Builder window
    ide.ai_builder.open = true;
    let ctx = egui::Context::default();
    let _ = space_browser::fonts::install_standard_fonts(&ctx);
    let vp = Rect::from_min_size(Pos2::ZERO, Vec2::new(1440.0, 960.0));
    let mut last_out = None;
    for step in 0..3 {
        last_out = Some(ctx.run(
            egui::RawInput {
                screen_rect: Some(vp),
                time: Some(step as f64 * 0.05),
                ..Default::default()
            },
            |ctx| {
                let _ = ide.render_ui(ctx, false);
            },
        ));
    }
    let texts = collect_texts_from_output(&last_out.unwrap().shapes);
    assert!(
        texts.iter().any(|(t, _)| t.contains("🤖 AI Builder")),
        "SpaceIDE top toolbar must display '🤖 AI Builder' button!"
    );
    assert!(
        texts
            .iter()
            .any(|(t, _)| t.contains("Generate Startup Webpage & Control SpaceIDE Now")),
        "AI Builder window must display '🚀 Generate Startup Webpage & Control SpaceIDE Now' button!"
    );

    // 4. Write user body text idea + specify `media` picture directory -> generate startup webpage via AI controller
    let user_idea = "# Our Botanical Observatory\nWe explore deep space photography and acoustic restoration from our studio.\n\n# Crafted With Native GPU Media\nEvery section pairs our story with high-resolution pictures from our folder.";
    let (generated_sml, action_log) =
        ide.build_website_with_ai("Botanical Observatory Studio", user_idea, "media");

    assert!(
        action_log.len() >= 6,
        "Expected AI controller to execute and log interface building steps, got: {:?}",
        action_log
    );
    let parsed_doc = SmlParser::new(&generated_sml)
        .parse_document()
        .expect("AI-generated startup webpage SML must parse cleanly");
    assert_eq!(
        parsed_doc.title.as_deref(),
        Some("Botanical Observatory Studio")
    );
    assert!(parsed_doc.bool_prop("hide_title_banner", false));
    assert!(parsed_doc.children.iter().any(|c| c.kind == "navbar"));
    assert!(parsed_doc.children.iter().any(|c| c.kind == "banner"));
    assert!(generated_sml.contains("Our Botanical Observatory"));
    assert!(generated_sml.contains("Crafted With Native GPU Media"));
    assert!(generated_sml.contains("snap_vertical: true"));
    assert!(generated_sml.contains("ratio: 4-3"));
}

#[test]
fn test_ide_text_alignment_justify_wrap_fix_and_right_click_menu() {
    use space_browser::ide::SpaceIdeWorkspace;

    let sample_sml = r#"space "Alignment & Wrap Test" (version: "0.9.0", hide_title_banner: true) {
        @theme {
            mode: dark
            background: #090b10
            surface: rgba(18, 22, 32, 0.88)
            accent: #38bdf8
        }
        grid (columns: 12, gap: 16px) {
            panel "Alignment Target Panel" (span: 12, align: left, wrap: true) {
                headline: "Short Alignment Probe Line"
                "Long multi-word paragraph for testing left, center, right, and full justification alignment across the SpaceIDE visual canvas without disappearing when wrap is toggled."
            }
        }
    }"#;

    let mut ide = SpaceIdeWorkspace::from_sml_source(sample_sml.to_string(), None);
    let ctx = egui::Context::default();
    let _ = space_browser::fonts::install_standard_fonts(&ctx);
    let vp = Rect::from_min_size(Pos2::ZERO, Vec2::new(1440.0, 900.0));

    let measure_probe_x = |ctx: &egui::Context, ide: &mut SpaceIdeWorkspace| -> (f32, Vec<(String, Rect)>) {
        let mut out = None;
        for step in 0..2 {
            out = Some(ctx.run(
                egui::RawInput {
                    screen_rect: Some(vp),
                    time: Some(step as f64 * 0.05),
                    ..Default::default()
                },
                |ctx| {
                    let _ = ide.render_ui(ctx, false);
                },
            ));
        }
        let texts = collect_texts_from_output(&out.unwrap().shapes);
        let probe_x = texts
            .iter()
            .find(|(t, r)| r.left() < 900.0 && t.contains("Short Alignment Probe Line"))
            .map(|(_, r)| r.left())
            .expect("Expected 'Short Alignment Probe Line' on SpaceIDE visual canvas");
        (probe_x, texts)
    };

    // 1. Verify '⬅ Left', '↔ Center', '➡ Right', and '☰ Justify' buttons are visible in SpaceIDE toolbar
    let (left_x, texts_left) = measure_probe_x(&ctx, &mut ide);
    for btn in ["⬅ Left", "↔ Center", "➡ Right", "☰ Justify", "↩ Wrap"] {
        assert!(
            texts_left.iter().any(|(t, _)| t.contains(btn)),
            "SpaceIDE toolbar must display {:?} button!",
            btn
        );
    }

    // 2. Apply Center alignment -> verify text visually moves to the center on the SpaceIDE canvas (even while selected!)
    assert!(ide.apply_alignment("center"));
    assert!(ide.raw_sml.contains("align: center"));
    let (center_x, _) = measure_probe_x(&ctx, &mut ide);
    assert!(
        center_x > left_x + 120.0,
        "Center-aligned text on SpaceIDE canvas must shift right of left-aligned text! left_x={}, center_x={}",
        left_x,
        center_x
    );

    // 3. Apply Right alignment -> verify text visually moves to the right edge on the SpaceIDE canvas
    assert!(ide.apply_alignment("right"));
    assert!(ide.raw_sml.contains("align: right"));
    let (right_x, _) = measure_probe_x(&ctx, &mut ide);
    assert!(
        right_x > center_x + 120.0,
        "Right-aligned text on SpaceIDE canvas must shift right of center-aligned text! center_x={}, right_x={}",
        center_x,
        right_x
    );

    // 4. Apply Justification (`align: justify`) via the right-click text highlight menu signal (`__ide_context_align_req`)
    ctx.data_mut(|d| {
        d.insert_temp(
            egui::Id::new("__ide_context_align_req"),
            "justify".to_string(),
        )
    });
    let (_, texts_justify) = measure_probe_x(&ctx, &mut ide);
    assert!(
        ide.raw_sml.contains("align: justify"),
        "Right-click text highlight menu Justification option must set `align: justify` in SML!"
    );
    assert!(
        texts_justify
            .iter()
            .any(|(t, r)| r.left() < 900.0 && t.contains("Short Alignment Probe Line")),
        "Justified text must render cleanly on SpaceIDE canvas"
    );

    // 4b. Click off to another section (`ide.selected_path = None`) -> verify the unselected paragraph
    //     on the SpaceIDE canvas STILL renders with `galley.job.justify == true` (never reverting to left)!
    ide.selected_path = None;
    ide.selected_body_idx = None;
    let out_unselected = ctx.run(
        egui::RawInput {
            screen_rect: Some(vp),
            time: Some(0.5),
            ..Default::default()
        },
        |ctx| {
            let _ = ide.render_ui(ctx, false);
        },
    );
    fn has_justified_galley(shape: &egui::epaint::Shape, needle: &str) -> bool {
        match shape {
            egui::epaint::Shape::Text(ts) => {
                ts.galley.text().contains(needle) && ts.galley.job.justify
            }
            egui::epaint::Shape::Vec(v) => v.iter().any(|s| has_justified_galley(s, needle)),
            _ => false,
        }
    }
    assert!(
        out_unselected
            .shapes
            .iter()
            .any(|cs| has_justified_galley(&cs.shape, "Long multi-word paragraph")),
        "When clicking off to another section in SpaceIDE, justified text must stay justified (galley.job.justify == true) and never revert to left!"
    );
    // Re-select panel for step 5
    ide.selected_path = Some(vec![1, 0]);

    // 5. Toggle `↩ Wrap` OFF (`wrap: false`) -> verify text in SpaceIDE does NOT disappear!
    assert!(ide.toggle_word_wrap());
    assert!(ide.raw_sml.contains("wrap: false"));
    let (_, texts_unwrapped) = measure_probe_x(&ctx, &mut ide);
    assert!(
        texts_unwrapped
            .iter()
            .any(|(t, r)| r.left() < 900.0 && t.contains("Short Alignment Probe Line")),
        "When Wrap is toggled OFF (wrap: false), headline text must NOT disappear from SpaceIDE canvas!"
    );
    assert!(
        texts_unwrapped
            .iter()
            .any(|(t, r)| r.left() < 900.0 && t.contains("Long multi-word paragraph")),
        "When Wrap is toggled OFF (wrap: false), body paragraph text must NOT disappear from SpaceIDE canvas!"
    );
}

#[test]
fn test_ide_bold_button_and_browser_broken_sml_error_recovery() {
    let ctx = egui::Context::default();
    space_browser::fonts::install_standard_fonts(&ctx);

    // 1. Verify SpaceIDE Bold button (`toggle_selected_bold`) switches text to `<font>-bold` family
    //    both while selected (`TextEdit`) and when unselected (`Label`), and inherits into child `<p>` blocks.
    let sml = r##"space "Bold Test" (hide_author: true, hide_theme_icon: true) {
    @theme {
        mode: dark
        font_body: system-ui
        font_heading: helvetica
    }
    grid (columns: 12, gap: 16px) {
        panel "Bold Probe Panel" (span: 12) {
            "Direct body paragraph for bold test"
            p {
                "Nested child paragraph for bold inheritance test"
            }
        }
    }
}"##;

    let mut ide = SpaceIdeWorkspace::from_sml_source(sml.to_string(), None);
    ide.show_code_panel = false;
    ide.selected_path = Some(vec![1, 0]);

    fn find_text_font_family(shapes: &[egui::epaint::ClippedShape], needle: &str) -> Option<String> {
        fn walk(s: &egui::epaint::Shape, needle: &str) -> Option<String> {
            match s {
                egui::epaint::Shape::Text(ts) => {
                    if ts.galley.job.text.contains(needle) {
                        if let Some(sec) = ts.galley.job.sections.first() {
                            return Some(format!("{:?}", sec.format.font_id.family));
                        }
                    }
                    None
                }
                egui::epaint::Shape::Vec(v) => v.iter().find_map(|c| walk(c, needle)),
                _ => None,
            }
        }
        shapes.iter().find_map(|cs| walk(&cs.shape, needle))
    }

    let raw_in = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::Vec2::new(1280.0, 800.0),
        )),
        ..Default::default()
    };

    // Before clicking Bold: regular font family (`Name("system-ui")`)
    let out_regular = ctx.run(raw_in.clone(), |ctx| {
        let _ = ide.render_ui(ctx, false);
    });
    let fam_before = find_text_font_family(&out_regular.shapes, "Direct body paragraph")
        .expect("found direct body paragraph");
    assert!(
        !fam_before.contains("-bold"),
        "Expected regular font family before clicking Bold, got {}",
        fam_before
    );

    // Click Bold (`B`) in SpaceIDE while panel is selected
    assert!(ide.toggle_selected_bold());
    assert!(ide.raw_sml.contains("weight: bold"));

    // Verify selected (`TextEdit`) renders with `-bold` font family AND child `<p>` inherits `-bold`
    let out_bold_selected = ctx.run(raw_in.clone(), |ctx| {
        let _ = ide.render_ui(ctx, false);
    });
    let fam_bold_sel = find_text_font_family(&out_bold_selected.shapes, "Direct body paragraph")
        .expect("found direct body paragraph when bold selected");
    assert!(
        fam_bold_sel.contains("system-ui-bold"),
        "Expected system-ui-bold when Bold is enabled on selected panel, got {}",
        fam_bold_sel
    );
    let fam_child_bold = find_text_font_family(&out_bold_selected.shapes, "Nested child paragraph")
        .expect("found nested child paragraph");
    assert!(
        fam_child_bold.contains("system-ui-bold"),
        "Expected nested child <p> to inherit system-ui-bold from parent panel, got {}",
        fam_child_bold
    );

    // Click off to unselect (`selected_path = None`) -> verify unselected `Label` also keeps `-bold`!
    ide.selected_path = None;
    let out_bold_unselected = ctx.run(raw_in.clone(), |ctx| {
        let _ = ide.render_ui(ctx, false);
    });
    let fam_bold_unsel =
        find_text_font_family(&out_bold_unselected.shapes, "Direct body paragraph")
            .expect("found direct body paragraph when unselected");
    assert!(
        fam_bold_unsel.contains("system-ui-bold"),
        "Expected system-ui-bold to persist when unselected, got {}",
        fam_bold_unsel
    );

    // Toggle Bold OFF -> back to regular
    ide.selected_path = Some(vec![1, 0]);
    assert!(ide.toggle_selected_bold());
    let out_unbold = ctx.run(raw_in.clone(), |ctx| {
        let _ = ide.render_ui(ctx, false);
    });
    let fam_after_unbold = find_text_font_family(&out_unbold.shapes, "Direct body paragraph")
        .expect("found direct body paragraph after unbold");
    assert!(
        !fam_after_unbold.contains("-bold"),
        "Expected regular font family after toggling Bold off, got {}",
        fam_after_unbold
    );

    // 2. Verify SpaceBrowser runs broken `.space` webpages with errors in them (like broken HTML)!
    let broken_sml_page = r##"space "Broken Webpage Resilience Test" (version: "0.9.0", hide_title_banner: true {
    @theme {
        mode: dark
        background: #050811
        accent: #38bdf8
    }
    navbar "BROKEN PAGE NAV" {
        nav_link "Home" (href: "space://home.space"
    }
    grid (columns: 12, gap: 16px) {
        panel "First Valid Panel Before Syntax Error" (span: 6, weight: bold {
            headline: "Unclosed Parens & Unclosed Quote Below
            "First survivable paragraph inside broken panel."
        }
        ??? @@@ broken_stray_tokens_between_panels !!!
        panel "Second Panel After Stray Garbage" (span: 6) {
            "Second survivable paragraph after stray syntax error."
        }
    }
}
}
panel "Third Panel After Extra Closing Braces" (span: 12) {
    "Third survivable paragraph even after extra closing braces and missing final brace!"
"##;

    // Strict parser must fail on this intentionally broken document:
    assert!(
        space_browser::parser::SmlParser::new(broken_sml_page)
            .parse_document()
            .is_err(),
        "Strict parser should reject broken_sml_page"
    );

    // Write broken `.space` file to temp disk and open it in SpaceBrowserApp:
    let tmp_broken_path =
        std::env::temp_dir().join("space_browser_broken_recovery_regression.space");
    std::fs::write(&tmp_broken_path, broken_sml_page).expect("write temp broken space file");

    let mut app = SpaceBrowserApp::default();
    app.navigate_to(&tmp_broken_path.display().to_string());
    assert!(
        app.ast.is_ok(),
        "SpaceBrowserApp must recover an Ok(SmlNode) AST for broken .space webpages!"
    );

    let browser_out = ctx.run(raw_in, |ctx| {
        app.render_ui(ctx, None);
    });
    let browser_texts = collect_texts_from_output(&browser_out.shapes);
    assert!(
        !browser_texts.iter().any(|(t, _)| t.contains("SML Parse Error")),
        "SpaceBrowser must NOT refuse to render broken .space webpages with an SML Parse Error screen!"
    );
    for expected_rendered_text in [
        "First survivable paragraph inside broken panel.",
        "Second survivable paragraph after stray syntax error.",
        "Third survivable paragraph even after extra closing braces",
    ] {
        assert!(
            browser_texts
                .iter()
                .any(|(t, _)| t.contains(expected_rendered_text)),
            "Expected SpaceBrowser to render {:?} on the broken webpage! Rendered texts: {:?}",
            expected_rendered_text,
            browser_texts
                .iter()
                .map(|(t, _)| t.as_str())
                .collect::<Vec<_>>()
        );
    }
    // Also verify the first panel (`weight: bold`) rendered its text in bold inside SpaceBrowser!
    let browser_bold_fam = find_text_font_family(
        &browser_out.shapes,
        "First survivable paragraph inside broken panel.",
    )
    .expect("found first survivable paragraph in SpaceBrowser");
    assert!(
        browser_bold_fam.contains("-bold"),
        "Expected SpaceBrowser to render weight: bold panel text using -bold font family, got {}",
        browser_bold_fam
    );

    let recovered_root = app.ast.as_ref().expect("recovered AST");
    let serialized = recovered_root.to_sml_string();
    assert!(
        serialized.contains("First Valid Panel Before Syntax Error")
            && serialized.contains("First survivable paragraph inside broken panel.")
            && serialized.contains("Second Panel After Stray Garbage")
            && serialized.contains("Second survivable paragraph after stray syntax error.")
            && serialized.contains("Third Panel After Extra Closing Braces")
            && serialized.contains("Third survivable paragraph even after extra closing braces"),
        "Recovered AST must preserve all three panels and their text across syntax errors! Got:\n{}",
        serialized
    );

    let _ = std::fs::remove_file(&tmp_broken_path);
}

#[test]
fn test_ide_inline_links_right_click_and_link_color() {
    let ctx = egui::Context::default();
    space_browser::fonts::install_standard_fonts(&ctx);

    // 1. Unit-level check of char-range selection -> inline link wrapping, updating, and removal
    let orig = "Welcome to the Media Hub and explore our Starship Bridge today.";
    // Highlight "Media Hub" (char range 15..24)
    let (linked, s0, e0) = space_browser::parser::apply_inline_link_to_char_range(
        orig,
        15,
        24,
        "space://media_showcase.space",
    );
    assert_eq!(
        linked,
        "Welcome to the [Media Hub](space://media_showcase.space) and explore our Starship Bridge today."
    );
    assert!(
        space_browser::parser::find_inline_link_at_char_range(&linked, s0, e0).is_some(),
        "Should detect existing inline link at wrapped char range"
    );

    // Update existing inline link URL in place when selection is inside it
    let (relinked, s1, e1) = space_browser::parser::apply_inline_link_to_char_range(
        &linked,
        s0 + 1,
        s0 + 6,
        "space://ide_guide.space",
    );
    assert_eq!(
        relinked,
        "Welcome to the [Media Hub](space://ide_guide.space) and explore our Starship Bridge today."
    );

    // Unwrap/remove inline link
    let unlinked =
        space_browser::parser::remove_inline_link_at_char_range(&relinked, s1, e1);
    assert_eq!(unlinked, orig);

    // 2. Verify SpaceIDE inline link creation on body text & heading + Link Text Colour (`link_color`)
    let sml = r##"space "Inline Link Test" (hide_author: true, hide_theme_icon: true) {
    @theme {
        mode: dark
        color: #f8fafc
        accent: #d4af37
    }
    grid (columns: 12, gap: 16px) {
        panel "Link Demo Panel" (span: 12, color: #f8fafc) {
            h2 "Explore the Interactive Command Desk"
            "Read our Media Hub documentation or visit the IDE Guide for tutorials."
        }
    }
}"##;

    let mut ide = SpaceIdeWorkspace::from_sml_source(sml.to_string(), None);
    ide.show_code_panel = false;
    // Select the body paragraph on the panel (`path = [1, 0]`, `body_idx = Some(0)`)
    ide.selected_path = Some(vec![1, 0]);
    ide.selected_body_idx = Some(0);

    // Link "Media Hub" inside body paragraph
    assert!(ide.add_inline_link_to_selected_text(
        Some("Media Hub"),
        "space://media_showcase.space"
    ));
    assert!(
        ide.raw_sml
            .contains("[Media Hub](space://media_showcase.space)"),
        "Expected body paragraph to contain inline link [Media Hub](space://media_showcase.space), got:\n{}",
        ide.raw_sml
    );

    // Select the h2 heading (`path = [1, 0, 0]`) and link "Command Desk" inside the heading
    ide.selected_path = Some(vec![1, 0, 0]);
    ide.selected_body_idx = None;
    assert!(ide.add_inline_link_to_selected_text(
        Some("Command Desk"),
        "space://home.space"
    ));
    assert!(
        ide.raw_sml
            .contains("Explore the Interactive [Command Desk](space://home.space)"),
        "Expected heading to contain inline link [Command Desk](space://home.space), got:\n{}",
        ide.raw_sml
    );

    // Choose a custom Link Text colour (`link_color: #38bdf8` Sky Blue) on the parent panel (`[1, 0]`)
    ide.selected_path = Some(vec![1, 0]);
    ide.apply_color_to_target("link_color", [56, 189, 248, 255], true);
    assert!(
        ide.raw_sml.contains("link_color: #38bdf8"),
        "Expected link_color: #38bdf8 in SML after choosing Link Text colour, got:\n{}",
        ide.raw_sml
    );

    fn find_galley_with_text(
        shapes: &[egui::epaint::ClippedShape],
        needle: &str,
    ) -> Option<(egui::Pos2, std::sync::Arc<egui::Galley>)> {
        fn walk(
            s: &egui::epaint::Shape,
            needle: &str,
        ) -> Option<(egui::Pos2, std::sync::Arc<egui::Galley>)> {
            match s {
                egui::epaint::Shape::Text(ts) => {
                    if ts.galley.job.text.contains(needle) {
                        return Some((ts.pos, ts.galley.clone()));
                    }
                    None
                }
                egui::epaint::Shape::Vec(v) => v.iter().find_map(|c| walk(c, needle)),
                _ => None,
            }
        }
        shapes.iter().find_map(|cs| walk(&cs.shape, needle))
    }

    let raw_in = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::Vec2::new(1280.0, 800.0),
        )),
        ..Default::default()
    };

    // Unselect in SpaceIDE (`selected_path = None`) and verify SpaceIDE renders clean label text
    // with the linked section colored `#38bdf8` (`Color32::from_rgb(56, 189, 248)`) and underlined!
    ide.selected_path = None;
    let ide_out = ctx.run(raw_in.clone(), |ctx| {
        let _ = ide.render_ui(ctx, false);
    });
    let (_, ide_para_galley) =
        find_galley_with_text(&ide_out.shapes, "Read our Media Hub documentation")
            .expect("SpaceIDE should display clean 'Read our Media Hub documentation' text when unselected");
    let sky_blue = egui::Color32::from_rgb(56, 189, 248);
    assert!(
        ide_para_galley.job.sections.iter().any(|sec| {
            let slice = &ide_para_galley.job.text[sec.byte_range.clone()];
            slice == "Media Hub"
                && sec.format.color == sky_blue
                && sec.format.underline != egui::Stroke::NONE
        }),
        "Expected 'Media Hub' section in SpaceIDE paragraph Galley to have link_color {:?} and underline! Sections: {:?}",
        sky_blue,
        ide_para_galley
            .job
            .sections
            .iter()
            .map(|s| (
                &ide_para_galley.job.text[s.byte_range.clone()],
                s.format.color,
                s.format.underline
            ))
            .collect::<Vec<_>>()
    );
    let (_, ide_h2_galley) =
        find_galley_with_text(&ide_out.shapes, "Explore the Interactive Command Desk")
            .expect("SpaceIDE should display clean 'Explore the Interactive Command Desk' heading");
    assert!(
        ide_h2_galley.job.sections.iter().any(|sec| {
            let slice = &ide_h2_galley.job.text[sec.byte_range.clone()];
            slice == "Command Desk"
                && sec.format.color == sky_blue
                && sec.format.underline != egui::Stroke::NONE
        }),
        "Expected 'Command Desk' section in SpaceIDE heading Galley to inherit link_color {:?} and underline!",
        sky_blue
    );

    // 3. Render the same SML in SpaceBrowserApp and verify:
    //    - Inline link syntax `[...](...)` is hidden, leaving clean text
    //    - Linked words in paragraph and heading use `link_color` (`#38bdf8`) and underline
    //    - Clicking the inline linked word "Media Hub" navigates SpaceBrowserApp to `space://media_showcase.space`!
    let tmp_inline_link_page =
        std::env::temp_dir().join("space_browser_inline_link_regression.space");
    std::fs::write(&tmp_inline_link_page, &ide.raw_sml).expect("write temp inline link space file");

    let mut app = SpaceBrowserApp::default();
    app.navigate_to(&tmp_inline_link_page.display().to_string());
    let browser_out = ctx.run(raw_in.clone(), |ctx| {
        app.render_ui(ctx, None);
    });

    let (para_pos, browser_para_galley) =
        find_galley_with_text(&browser_out.shapes, "Read our Media Hub documentation")
            .expect("SpaceBrowser should render clean paragraph text with inline link");
    assert!(
        !browser_para_galley.job.text.contains("space://media_showcase.space"),
        "SpaceBrowser must not show raw markdown URL in rendered paragraph text!"
    );
    assert!(
        browser_para_galley.job.sections.iter().any(|sec| {
            let slice = &browser_para_galley.job.text[sec.byte_range.clone()];
            slice == "Media Hub"
                && sec.format.color == sky_blue
                && sec.format.underline != egui::Stroke::NONE
        }),
        "Expected 'Media Hub' in SpaceBrowser paragraph to render with link_color {:?} and underline",
        sky_blue
    );

    // Compute the screen position of "Media Hub" (char index 11 inside "Read our Media Hub...")
    let r_char = browser_para_galley.pos_from_ccursor(egui::text::CCursor::new(11));
    let click_pos = egui::Pos2::new(
        para_pos.x + r_char.min.x + 4.0,
        para_pos.y + r_char.center().y,
    );

    // Simulate clicking on the word "Media Hub" in SpaceBrowser
    let mut click_down = raw_in.clone();
    click_down.events = vec![
        egui::Event::PointerMoved(click_pos),
        egui::Event::PointerButton {
            pos: click_pos,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        },
    ];
    let _ = ctx.run(click_down, |ctx| {
        app.render_ui(ctx, None);
    });

    let mut click_up = raw_in;
    click_up.events = vec![egui::Event::PointerButton {
        pos: click_pos,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    }];
    let _ = ctx.run(click_up, |ctx| {
        app.render_ui(ctx, None);
    });

    assert!(
        app.address_bar.contains("media_showcase.space"),
        "Clicking inline linked word 'Media Hub' in SpaceBrowser should navigate to media_showcase.space, but address_bar is {:?}",
        app.address_bar
    );

    let _ = std::fs::remove_file(&tmp_inline_link_page);
}

#[test]
fn test_navbar_resize_stability_wallpaper_borders_and_flush_top() {
    let ctx = egui::Context::default();
    space_browser::fonts::install_standard_fonts(&ctx);

    // 1. Navbar resize stability in SpaceBrowserApp: resizing narrower and wider repeatedly
    //    must NEVER cause the navbar height to feedback-loop and fill the display!
    let mut app = SpaceBrowserApp::default();
    app.navigate_to("space://home.space");

    fn find_navbar_rect(shapes: &[egui::epaint::ClippedShape]) -> Option<egui::Rect> {
        // The navbar is the top band containing "INTERNET 2 // STARSHIP BRIDGE" or nav links
        fn walk_text_y(s: &egui::epaint::Shape, needle: &str) -> Option<f32> {
            match s {
                egui::epaint::Shape::Text(ts) => {
                    if ts.galley.job.text.contains(needle) {
                        return Some(ts.pos.y);
                    }
                    None
                }
                egui::epaint::Shape::Vec(v) => v.iter().find_map(|c| walk_text_y(c, needle)),
                _ => None,
            }
        }
        let mut min_y = f32::INFINITY;
        let mut max_y = f32::NEG_INFINITY;
        for needle in ["1080p Cinema", "Stardust & GIF Lab", "Space Code & SQL", "SML Spec"] {
            if let Some(y) = shapes.iter().find_map(|cs| walk_text_y(&cs.shape, needle)) {
                min_y = min_y.min(y);
                max_y = max_y.max(y);
            }
        }
        if min_y.is_finite() && max_y.is_finite() {
            Some(egui::Rect::from_min_max(
                egui::Pos2::new(0.0, min_y),
                egui::Pos2::new(100.0, max_y + 24.0),
            ))
        } else {
            None
        }
    }

    for &(w, h) in &[
        (1280.0_f32, 800.0_f32),
        (720.0, 800.0),
        (560.0, 800.0),
        (900.0, 800.0),
        (1280.0, 800.0),
        (680.0, 800.0),
    ] {
        let raw_in = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::Vec2::new(w, h),
            )),
            ..Default::default()
        };
        let mut last_nav_h = 0.0_f32;
        for _ in 0..12 {
            let out = ctx.run(raw_in.clone(), |ctx| {
                app.render_ui(ctx, None);
            });
            if let Some(r) = find_navbar_rect(&out.shapes) {
                last_nav_h = r.height();
            }
        }
        assert!(
            last_nav_h > 10.0 && last_nav_h < 220.0,
            "Navbar height at {}x{} must remain compact and NOT grow to fill the display! Got {:.1}px",
            w,
            h,
            last_nav_h
        );
    }

    // 2. SpaceIDE: Flush-top navbar/banner, transparent border, 0px square corners, and page/panel wallpapers
    let sml = r##"space "Wallpaper & Flush Top Test" (hide_author: true, hide_theme_icon: true, hide_title_banner: true) {
    @theme {
        mode: dark
        background: #090b10
    }
    navbar "TOP BAR" (radius: 0px, border_color: transparent, border_width: 0px) {
        nav_link "Home" (href: "space://home.space")
    }
    grid (columns: 12, gap: 16px) {
        panel "Wallpaper Panel" (span: 12, radius: 0px, border_color: transparent, border_width: 0px) {
            "Panel content over repeated wallpaper."
        }
    }
}"##;

    let mut ide = SpaceIdeWorkspace::from_sml_source(sml.to_string(), None);
    ide.show_code_panel = false;

    // Apply website wallpaper (repeat) and panel wallpaper (repeat)
    assert!(ide.set_page_wallpaper(Some("media/Space.jpeg"), Some("repeat")));
    assert!(ide.set_node_wallpaper(&[1, 0], Some("media/Space.jpeg"), Some("repeat")));
    assert!(ide.raw_sml.contains("bg_image: \"media/Space.jpeg\"") || ide.raw_sml.contains("bg_image: media/Space.jpeg"));
    assert!(ide.raw_sml.contains("bg_mode: repeat") || ide.raw_sml.contains("bg_mode: \"repeat\""));

    // Apply transparent border via color target
    ide.selected_path = Some(vec![1, 0]);
    assert!(ide.apply_color_to_target("border_color", [0, 0, 0, 0], true));
    assert!(ide.raw_sml.contains("border_color: transparent"));
    ide.selected_path = None;

    let raw_in = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::Vec2::new(1280.0, 800.0),
        )),
        ..Default::default()
    };
    let out_flush = ctx.run(raw_in.clone(), |ctx| {
        let _ = ide.render_ui(ctx, false);
    });
    // Find the y position of the top navbar text "TOP BAR" -> should be near the canvas top (no 18px top margin)
    let find_text_y = |shapes: &[egui::epaint::ClippedShape], needle: &str| -> Option<f32> {
        fn walk(s: &egui::epaint::Shape, needle: &str) -> Option<f32> {
            match s {
                egui::epaint::Shape::Text(ts) => {
                    if ts.galley.job.text.contains(needle) {
                        return Some(ts.pos.y);
                    }
                    None
                }
                egui::epaint::Shape::Vec(v) => v.iter().find_map(|c| walk(c, needle)),
                _ => None,
            }
        }
        shapes.iter().find_map(|cs| walk(&cs.shape, needle))
    };

    let y_flush = find_text_y(&out_flush.shapes, "TOP BAR").expect("find TOP BAR when flush");
    assert!(ide.set_page_margin(Some(24.0)));
    let out_margined = ctx.run(raw_in, |ctx| {
        let _ = ide.render_ui(ctx, false);
    });
    let y_margined = find_text_y(&out_margined.shapes, "TOP BAR").expect("find TOP BAR when margined");
    assert!(
        y_margined >= y_flush + 20.0,
        "Expected TOP BAR to sit flush at top ({:.1}) vs when 24px page_margin is selected ({:.1})",
        y_flush,
        y_margined
    );
}

#[test]
fn test_ide_button_fill_single_para_align_bullets_and_url_input() {
    let ctx = egui::Context::default();
    space_browser::fonts::install_standard_fonts(&ctx);

    let sml = r##"space "IDE Fixes Test" (hide_author: true, hide_theme_icon: true, hide_title_banner: true) {
    @theme {
        mode: dark
        background: #090b10
    }
    grid (columns: 12, gap: 16px) {
        panel "Multi Para Panel" (span: 12) {
            "First paragraph stays left"
            "Second paragraph gets centered"
            "Third paragraph stays left"
            button "Launch Action" (href: "space://home.space")
        }
    }
}"##;

    let mut ide = SpaceIdeWorkspace::from_sml_source(sml.to_string(), None);
    ide.show_code_panel = false;

    let raw_in = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::Vec2::new(1280.0, 800.0),
        )),
        ..Default::default()
    };

    // 1. Button background color update renders with exact chosen Color32
    ide.selected_path = Some(vec![1, 0, 0]);
    assert!(ide.apply_color_to_target("background", [244, 63, 94, 255], true));
    ide.selected_path = None;
    let out_btn = ctx.run(raw_in.clone(), |ctx| {
        let _ = ide.render_ui(ctx, false);
    });
    let rose = egui::Color32::from_rgb(244, 63, 94);
    fn has_rect_fill(shapes: &[egui::epaint::ClippedShape], target: egui::Color32) -> bool {
        fn walk(s: &egui::epaint::Shape, target: egui::Color32) -> bool {
            match s {
                egui::epaint::Shape::Rect(rs) => rs.fill == target,
                egui::epaint::Shape::Vec(v) => v.iter().any(|c| walk(c, target)),
                _ => false,
            }
        }
        shapes.iter().any(|cs| walk(&cs.shape, target))
    }
    assert!(
        has_rect_fill(&out_btn.shapes, rose),
        "Button background color must update visibly in SpaceIDE when background color is changed!"
    );

    // 2. Aligning ONE highlighted paragraph inside a panel must NOT align the other paragraphs
    ide.selected_path = Some(vec![1, 0]);
    ide.selected_body_idx = Some(1);
    assert!(ide.apply_alignment("center"));

    let out_align = ctx.run(raw_in.clone(), |ctx| {
        let _ = ide.render_ui(ctx, false);
    });
    fn find_halign(shapes: &[egui::epaint::ClippedShape], needle: &str) -> Option<egui::Align> {
        fn walk(s: &egui::epaint::Shape, needle: &str) -> Option<egui::Align> {
            match s {
                egui::epaint::Shape::Text(ts) => {
                    if ts.galley.job.text.contains(needle) {
                        return Some(ts.galley.job.halign);
                    }
                    None
                }
                egui::epaint::Shape::Vec(v) => v.iter().find_map(|c| walk(c, needle)),
                _ => None,
            }
        }
        shapes.iter().find_map(|cs| walk(&cs.shape, needle))
    }
    assert_eq!(
        find_halign(&out_align.shapes, "First paragraph stays left"),
        Some(egui::Align::Min),
        "First paragraph must remain left-aligned!"
    );
    assert_eq!(
        find_halign(&out_align.shapes, "Second paragraph gets centered"),
        Some(egui::Align::Center),
        "Second paragraph must be centered!"
    );
    assert_eq!(
        find_halign(&out_align.shapes, "Third paragraph stays left"),
        Some(egui::Align::Min),
        "Third paragraph must remain left-aligned!"
    );

    // 3. Bullet points must show in SpaceIDE immediately (both on child <p> inheriting from selected panel AND when <p> itself is selected)!
    ide.selected_path = Some(vec![1, 0]);
    ide.selected_body_idx = None;
    assert!(ide.toggle_selected_bullets());
    let out_bullets = ctx.run(raw_in.clone(), |ctx| {
        let _ = ide.render_ui(ctx, false);
    });
    let texts_bullets = collect_texts_from_output(&out_bullets.shapes);
    assert!(
        texts_bullets.iter().any(|(t, _)| t.contains('•')),
        "Bullet points ('•') must be visible in SpaceIDE immediately when bullets are toggled on!"
    );

    ide.selected_path = Some(vec![1, 0, 0]);
    let out_bullets_sel_p = ctx.run(raw_in, |ctx| {
        let _ = ide.render_ui(ctx, false);
    });
    let texts_bullets_sel_p = collect_texts_from_output(&out_bullets_sel_p.shapes);
    assert!(
        texts_bullets_sel_p.iter().any(|(t, _)| t.trim() == "•"),
        "Bullet points ('•') must be visible in SpaceIDE even while the <p> itself is selected in TextEdit mode!"
    );
}

#[test]
fn test_webpage_zoom_scale_stability_no_redraw_oscillation() {
    let ctx = egui::Context::default();
    space_browser::fonts::install_standard_fonts(&ctx);

    let mut app = SpaceBrowserApp::default();
    app.navigate_to("space://home.space");

    let raw_in = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::Vec2::new(1024.0, 768.0),
        )),
        ..Default::default()
    };

    for &scale in &[0.7_f32, 0.9, 1.0, 1.2, 1.5, 1.8, 1.0] {
        app.set_zoom(&ctx, scale);
        let mut delays = Vec::new();
        for _ in 0..10 {
            let out = ctx.run(raw_in.clone(), |ctx| {
                app.render_ui(ctx, None);
            });
            let d = out
                .viewport_output
                .get(&egui::ViewportId::ROOT)
                .map(|vo| vo.repaint_delay)
                .unwrap_or(std::time::Duration::MAX);
            delays.push(d);
        }
        let last_delay = *delays.last().unwrap();
        assert!(
            last_delay > std::time::Duration::from_millis(20),
            "At zoom {:.1}x, layout must settle without immediate-frame redraw oscillation! Delays: {:?}",
            scale,
            delays
        );
    }

    // Also verify resizing the browser window width settles cleanly without redraw oscillation
    for &(w, h) in &[
        (1280.0_f32, 800.0_f32),
        (960.0, 800.0),
        (740.0, 800.0),
        (600.0, 800.0),
        (1100.0, 800.0),
        (820.0, 800.0),
    ] {
        let resized_in = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::Vec2::new(w, h),
            )),
            ..Default::default()
        };
        let mut delays = Vec::new();
        for _ in 0..10 {
            let out = ctx.run(resized_in.clone(), |ctx| {
                app.render_ui(ctx, None);
            });
            let d = out
                .viewport_output
                .get(&egui::ViewportId::ROOT)
                .map(|vo| vo.repaint_delay)
                .unwrap_or(std::time::Duration::MAX);
            delays.push(d);
        }
        let last_delay = *delays.last().unwrap();
        assert!(
            last_delay > std::time::Duration::from_millis(20),
            "At window size {}x{}, layout must settle without immediate-frame redraw oscillation! Delays: {:?}",
            w,
            h,
            delays
        );
    }
}

#[test]
fn test_print_studio_split_left_controls_right_preview() {
    let ctx = egui::Context::default();
    space_browser::fonts::install_standard_fonts(&ctx);

    let mut ps = space_browser::editing_tools::PrintStudioWindow::default();
    ps.doc_title = "Print Split Test".to_string();
    ps.doc_address = "space://home.space".to_string();
    ps.preview_text = "Sample printable body text for the right column paper sheet.".to_string();
    ps.open = true;

    let raw_in = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::Vec2::new(1280.0, 800.0),
        )),
        ..Default::default()
    };

    let _ = ctx.run(raw_in.clone(), |ctx| {
        let _ = ps.render_window(ctx);
    });
    let out = ctx.run(raw_in.clone(), |ctx| {
        let _ = ps.render_window(ctx);
    });

    fn find_text_x(shapes: &[egui::epaint::ClippedShape], needle: &str) -> Option<f32> {
        fn walk(s: &egui::epaint::Shape, needle: &str) -> Option<f32> {
            match s {
                egui::epaint::Shape::Text(ts) => {
                    if ts.galley.job.text.contains(needle) {
                        return Some(ts.pos.x);
                    }
                    None
                }
                egui::epaint::Shape::Vec(v) => v.iter().find_map(|c| walk(c, needle)),
                _ => None,
            }
        }
        shapes.iter().find_map(|cs| walk(&cs.shape, needle))
    }

    let left_x = find_text_x(&out.shapes, "Document & Print Settings")
        .expect("find left panel heading");
    let right_x = find_text_x(&out.shapes, "Print Preview")
        .expect("find right column preview heading");
    assert!(
        right_x > left_x + 250.0,
        "Expected Print Preview to sit in the right column to the right of the left controls panel! left_x={:.1}, right_x={:.1}",
        left_x,
        right_x
    );

    // Toggle off `include_header` ("Include Webpage Info (Title & URL)") and verify it hides the webpage header on the right paper sheet
    ps.include_header = false;
    let out_no_hdr = ctx.run(raw_in, |ctx| {
        let _ = ps.render_window(ctx);
    });
    assert!(
        find_text_x(&out_no_hdr.shapes, "Print Split Test")
            .map(|x| x < right_x)
            .unwrap_or(true),
        "When Include Webpage Info is unchecked, the webpage title/URL header should not appear on the right paper sheet!"
    );
}

#[test]
fn test_html_css_zen_garden_background_wallpaper_and_borders() {
    let html = r##"<!DOCTYPE html>
<html>
<head>
  <title>CSS Zen Garden: The Beauty of CSS Design</title>
  <style>
    body {
      margin: 0;
      color: #325050;
      background: #daede2 url("media/Space.jpeg") repeat;
      font-family: georgia, serif;
    }
    a { color: #0d8ba1; }
    .intro {
      background-image: url("media/internet2_hero.jpg");
      background-repeat: no-repeat;
      background-size: cover;
      border: none;
      padding: 20px;
    }
    .supporting {
      width: 66%;
      float: left;
      background-color: #ffffff;
      border: none;
    }
    .sidebar {
      width: 30%;
      float: right;
      background: #edf6f0 url("media/Space.jpeg") repeat;
      border: none;
    }
  </style>
</head>
<body>
  <div class="page-wrapper">
    <section class="intro" id="zen-intro">
      <h1>CSS Zen Garden</h1>
      <p>A demonstration of what can be accomplished through <a href="/214/">CSS-based design</a>.</p>
    </section>
    <div class="main supporting">
      <h3>So What is This About?</h3>
      <p>There is a continuing need to show the power of CSS.</p>
    </div>
    <aside class="sidebar">
      <h3>Select a Design</h3>
      <ul>
        <li><a href="/214/">Mid Century Modern</a></li>
      </ul>
    </aside>
  </div>
</body>
</html>"##;

    let sml = space_browser::html_converter::convert_html_to_sml(html);
    assert!(
        sml.contains("bg_image: \"media/Space.jpeg\"") && sml.contains("bg_mode: \"repeat\""),
        "Expected @theme to capture body background-image wallpaper & repeat mode, got:\n{}",
        sml
    );
    assert!(
        sml.contains("link_color: #0d8ba1"),
        "Expected @theme to capture `a` link_color, got:\n{}",
        sml
    );
    assert!(
        sml.contains("page_margin: \"0px\""),
        "Expected @theme to capture `body {{ margin: 0 }}` as page_margin: 0px, got:\n{}",
        sml
    );
    assert!(
        sml.contains("bg_image: \"media/internet2_hero.jpg\"") && sml.contains("bg_mode: \"cover\""),
        "Expected .intro section to receive bg_image + bg_mode: cover instead of a foreground image block, got:\n{}",
        sml
    );
    assert!(
        sml.contains("border_color: \"transparent\"") && sml.contains("border_width: \"0\""),
        "Expected CSS `border: none` to map to transparent border, got:\n{}",
        sml
    );
    assert!(
        !sml.contains("image (src: \"media/internet2_hero.jpg\", width: \"100%\")"),
        "Must NOT emit a foreground image block for a container's CSS background-image!\n{}",
        sml
    );

    // Ensure generated SML parses cleanly
    let parsed = space_browser::parser::SmlParser::new(&sml).parse_document();
    assert!(
        parsed.is_ok(),
        "Converted CSS Zen Garden SML must parse cleanly: {:?}\n{}",
        parsed.err(),
        sml
    );
}

#[test]
fn test_large_and_deep_html_translation_never_crashes() {
    // 1. Deeply nested HTML (2,500 levels) must not stack-overflow
    let mut deep_html = String::from("<!DOCTYPE html><html><body>");
    for _ in 0..2500 {
        deep_html.push_str("<div>");
    }
    deep_html.push_str("<p>Deep leaf text</p>");
    for _ in 0..2500 {
        deep_html.push_str("</div>");
    }
    deep_html.push_str("</body></html>");

    let deep_sml = space_browser::html_converter::try_convert_html_to_sml_with_base(&deep_html, None)
        .expect("Deeply nested HTML should complete safely instead of crashing");
    assert!(
        space_browser::parser::SmlParser::new(&deep_sml).parse_document().is_ok(),
        "Deeply nested HTML fallback SML must parse cleanly"
    );

    // 2. Huge sibling DOM (15,000 nodes) must complete safely with truncation notice
    let mut wide_html = String::from("<!DOCTYPE html><html><body>");
    for i in 0..15_000 {
        wide_html.push_str(&format!("<p>Row {}</p>", i));
    }
    wide_html.push_str("</body></html>");

    let wide_sml = space_browser::html_converter::try_convert_html_to_sml_with_base(&wide_html, None)
        .expect("Wide HTML should complete safely with truncation");
    assert!(
        wide_sml.contains("safely truncated"),
        "Expected truncation notice for 15,000-node HTML"
    );
    assert!(
        space_browser::parser::SmlParser::new(&wide_sml).parse_document().is_ok(),
        "Truncated wide HTML SML must parse cleanly"
    );

    // 3. Oversized (> 6 MB) HTML must bow out cleanly with Err and valid fallback card
    let mut huge_html = String::with_capacity(6_600_000);
    huge_html.push_str("<!DOCTYPE html><html><body><p>");
    huge_html.push_str(&"A".repeat(6_500_000));
    huge_html.push_str("</p></body></html>");

    let err = space_browser::html_converter::try_convert_html_to_sml_with_base(&huge_html, None)
        .expect_err("Oversized >6MB HTML should bow out cleanly with Err");
    assert!(
        err.contains("limit"),
        "Expected size limit error message, got: {}",
        err
    );

    let fallback_sml = space_browser::html_converter::convert_html_to_sml_with_base(&huge_html, None);
    assert!(
        fallback_sml.contains("Unable to Recode HTML Page"),
        "Expected fallback error card in SML, got: {}",
        fallback_sml
    );
    assert!(
        space_browser::parser::SmlParser::new(&fallback_sml).parse_document().is_ok(),
        "Fallback error card SML must parse cleanly"
    );
}

#[test]
fn test_sml_stylesheet_applies_shared_theme_and_element_styles() {
    let tmp_dir = std::env::temp_dir().join("space_browser_sml_stylesheet_test");
    let _ = std::fs::remove_dir_all(&tmp_dir);
    std::fs::create_dir_all(&tmp_dir).unwrap();

    let sheet_path = tmp_dir.join("site.sml");
    let page_path = tmp_dir.join("about.space");

    let sheet_src = r##"stylesheet "Test Site Theme" {
    @theme {
        mode: "light"
        background: "#f4f1ea"
        surface: "#ffffff"
        accent: "#2563eb"
        link_color: "#1d4ed8"
        page_margin: "0px"
    }

    card (bg: "#ffffff", border_color: "#cbd5e1", padding: "18px", radius: "12px")
    button (bg: "#2563eb", color: "#ffffff", radius: "8px")
    heading (color: "#1e3a8a")
}
"##;
    std::fs::write(&sheet_path, sheet_src).unwrap();

    let page_src = r##"space "About Us" (stylesheet: "site.sml") {
    container {
        heading "Welcome"
        card {
            text "Shared site card"
            button "Action" (href: "space://home.space")
        }
        button "Override" (bg: "#dc2626", href: "space://other.space")
    }
}
"##;
    std::fs::write(&page_path, page_src).unwrap();

    let mut root = space_browser::parser::SmlParser::new(page_src)
        .parse_document()
        .expect("Page SML should parse cleanly");

    let applied = space_browser::theme::apply_sml_stylesheet(&mut root, None, Some(&page_path))
        .expect("Stylesheet should load and apply cleanly");
    assert!(applied.is_some(), "Expected stylesheet path to be resolved");

    let theme = space_browser::theme::SpaceTheme::from_ast(&root);
    assert!(!theme.is_dark, "Expected light mode from .sml stylesheet");
    assert_eq!(theme.page_margin, Some(0.0));
    assert_eq!(theme.background, eframe::egui::Color32::from_rgb(0xf4, 0xf1, 0xea));
    assert_eq!(theme.accent, eframe::egui::Color32::from_rgb(0x25, 0x63, 0xeb));

    let container = &root.children[1]; // [0] is @theme inserted by stylesheet, [1] is container
    assert_eq!(container.kind, "container");
    let heading = &container.children[0];
    assert_eq!(heading.attr_or_prop("color"), Some("#1e3a8a"));
    let card = &container.children[1];
    assert_eq!(card.attr_or_prop("padding"), Some("18px"));
    let default_btn = &card.children[1];
    assert_eq!(default_btn.attr_or_prop("bg"), Some("#2563eb"));
    let override_btn = &container.children[2];
    assert_eq!(
        override_btn.attr_or_prop("bg"),
        Some("#dc2626"),
        "Explicit inline property on page element must override .sml stylesheet default"
    );

    // Also test SpaceIDE create_and_attach_sml_stylesheet keeps page raw_sml clean
    let mut ide = space_browser::ide::SpaceIdeWorkspace::default();
    ide.active_file_path = Some(page_path.clone());
    ide.raw_sml = r#"space "Page 2" { container { heading "Hello" } }"#.to_string();
    ide.reparse_ast();
    let exported_path = tmp_dir.join("exported.sml");
    let rel = ide
        .create_and_attach_sml_stylesheet(&exported_path)
        .expect("create_and_attach_sml_stylesheet should succeed");
    assert_eq!(rel, "exported.sml");
    assert!(exported_path.is_file());
    assert!(ide.raw_sml.contains("exported.sml"));

    let _ = std::fs::remove_dir_all(&tmp_dir);
}

#[test]
fn test_css_zen_garden_217_screen_filler_layout_and_colors() {
    let html = r##"<!DOCTYPE html>
<html lang="en">
<head>
    <meta charset="utf-8">
    <title>CSS Zen Garden: The Beauty of CSS Design</title>
    <style>
        body { background: #77c4d3; color: #333; font-family: verdana, arial, sans-serif; }
        h1 { background: #ea2e49; color: #fff; display: inline-block; padding: 0.5em 1em; }
        h2 { color: #fff; font-size: 6em; }
        section.intro { padding: 5%; }
        section.intro div.summary { color: #fff; }
        section.intro div.preamble { background: rgba(255,255,255,0.9); color: #333; padding: 5%; }
        div.main { padding: 5%; }
        aside.sidebar { background: rgba(246,247,146,0.9); padding: 5%; }
        footer { background: rgba(246,247,146,0.9); clear: both; color: #fff; padding: 1em 5%; width: 50%; }
        div.explanation { color: #fff; padding: 5%; }
        div.participation { background: rgba(234,46,73,0.9); color: #fff; padding: 5%; }
        div.benefits { background: rgba(255,255,255,0.9); padding: 5%; }
        div.requirements { background: rgba(255,255,255,0.9); padding: 5%; }
        @media screen and (min-width: 550px) {
            h2 { font-size: 8em; }
            section.intro { width: 66.6%; }
            aside.sidebar { position: absolute; right: 0; top: 2.5%; width: 32.75%; }
            div.explanation { float: left; width: 50%; }
            div.participation { float: left; width: 49%; }
            div.benefits { float: left; }
            div.requirements { float: left; }
        }
        @media screen and (min-width: 650px) {
            div.benefits { width: 30%; }
            div.requirements { width: 69%; }
        }
    </style>
</head>
<body id="css-zen-garden">
<div class="page-wrapper">
    <section class="intro" id="zen-intro">
        <header role="banner">
            <h1>CSS Zen Garden</h1>
            <h2>The Beauty of CSS Design</h2>
        </header>
        <div class="summary" id="zen-summary"><p>A demonstration of what can be accomplished visually through CSS-based design.</p></div>
        <div class="preamble" id="zen-preamble"><h3>The Road to Enlightenment</h3><p>Littering a dark and dreary road lay the past relics.</p></div>
    </section>
    <div class="main supporting" id="zen-supporting">
        <div class="explanation" id="zen-explanation"><h3>So What is This About?</h3><p>There is a continuing need to show the power of CSS.</p></div>
        <div class="participation" id="zen-participation"><h3>Participation</h3><p>Strong visual design has always been our focus.</p></div>
        <div class="benefits" id="zen-benefits"><h3>Benefits</h3><p>Why participate? For recognition, inspiration, and a resource.</p></div>
        <div class="requirements" id="zen-requirements"><h3>Requirements</h3><p>Where possible, we would like to see mostly CSS 1 &amp; 2.</p></div>
        <footer><a href="https://example.com">HTML</a> <a href="https://example.com">CSS</a></footer>
    </div>
    <aside class="sidebar" role="complementary">
        <div class="wrapper">
            <div class="design-selection"><h3>Select a Design:</h3><ul><li><a href="/217/">Screen Filler</a></li></ul></div>
        </div>
    </aside>
</div>
</body>
</html>"##;

    let sml = space_browser::html_converter::convert_html_to_sml_with_base(
        html,
        Some("https://csszengarden.com/217/"),
    );

    assert!(
        sml.contains("#77c4d3"),
        "Expected cyan-blue body background #77c4d3, got:\n{}",
        sml
    );
    assert!(
        sml.contains("card (background: \"#ea2e49\"") && sml.contains("h1 \"CSS Zen Garden\""),
        "Expected h1 wrapped in red #ea2e49 badge card, got:\n{}",
        sml
    );
    assert!(
        sml.contains("grid (columns: \"12\""),
        "Expected 12-col grid layout for intro+sidebar and 2x2 float panels, got:\n{}",
        sml
    );
    assert!(
        sml.contains("span: \"8\"") && sml.contains("span: \"4\"") && sml.contains("span: \"6\""),
        "Expected 8/4 intro+sidebar and 6/6 + 4/8 float column spans, got:\n{}",
        sml
    );
    assert!(
        space_browser::parser::SmlParser::new(&sml).parse_document().is_ok(),
        "Converted Zen Garden 217 SML must parse cleanly:\n{}",
        sml
    );
}

#[test]
fn test_css_zen_garden_213_under_the_sea_nested_images() {
    let html = r##"<!DOCTYPE html>
<html lang="en">
<head>
    <meta charset="utf-8">
    <title>CSS Zen Garden: Under the Sea</title>
    <style>
        body {
            background-image: url(/213/water.png);
            background-repeat: repeat-x;
            background-color: #F0ECD6;
        }
        .page-wrapper {
            width: 700px;
            background-image: url(/213/squid-blowfish.png);
            background-repeat: no-repeat;
            background-position: right top;
        }
        header h1 {
            background-image: url(/213/title.png);
            height: 195px;
            width: 290px;
            text-indent: -999px;
            overflow: hidden;
        }
        header h2 {
            background-image: url(/213/beauty.png);
            height: 234px;
            width: 33px;
            text-indent: -999px;
            overflow: hidden;
        }
        .preamble {
            background-image: url(/213/back.png);
        }
        .preamble h3 {
            background-image: url(/213/enlightenment.png);
            height: 45px;
            width: 242px;
            text-indent: 100%;
            overflow: hidden;
        }
        .supporting {
            background-image: url(/213/end.png);
            background-repeat: no-repeat;
            background-position: bottom;
            padding-bottom: 600px;
        }
        .sidebar {
            background-image: url(/213/menu-top.png);
            background-repeat: no-repeat;
            width: 225px;
            position: absolute;
            top: 300px;
            margin-left: 375px;
        }
        .extra1 {
            height: 800px;
            width: 100%;
            background-image: url(/213/critters.png);
            background-repeat: no-repeat;
        }
        .extra2 {
            height: 200px;
            width: 100%;
            background-image: url(/213/bottom.png);
            background-repeat: no-repeat;
        }
    </style>
</head>
<body>
<div class="page-wrapper">
    <section class="intro" id="zen-intro">
        <header role="banner">
            <h1>CSS Zen Garden</h1>
            <h2>The Beauty of CSS Design</h2>
        </header>
        <div class="preamble" id="zen-preamble">
            <h3>The Road to Enlightenment</h3>
            <p>Littering a dark and dreary road lay the past relics.</p>
        </div>
    </section>
    <div class="main supporting" id="zen-supporting">
        <div class="explanation"><p>There is a continuing need to show the power of CSS.</p></div>
    </div>
    <aside class="sidebar" role="complementary">
        <div class="wrapper">
            <ul><li><a href="/213/">Under the Sea</a></li></ul>
        </div>
    </aside>
</div>
<div class="extra1"></div>
<div class="extra2"></div>
</body>
</html>"##;

    let sml = space_browser::html_converter::convert_html_to_sml_with_base(
        html,
        Some("https://csszengarden.com/213/"),
    );

    assert!(
        sml.contains("water.png") && sml.contains("#f0ecd6"),
        "Expected body water.png wallpaper + #f0ecd6 background, got:\n{}",
        sml
    );
    assert!(
        sml.contains("image (src: \"https://csszengarden.com/213/title.png\", width: \"290\", height: \"195\")"),
        "Expected CSS image-replaced h1 to emit title.png image, got:\n{}",
        sml
    );
    assert!(
        sml.contains("image (src: \"https://csszengarden.com/213/enlightenment.png\", width: \"242\", height: \"45\")"),
        "Expected CSS image-replaced h3 to emit enlightenment.png image, got:\n{}",
        sml
    );
    assert!(
        sml.contains("image (src: \"https://csszengarden.com/213/end.png\", width: \"100%\")"),
        "Expected bottom-positioned end.png with padding-bottom 600px to emit as bottom image, got:\n{}",
        sml
    );
    assert!(
        sml.contains("critters.png") && sml.contains("bottom.png"),
        "Expected extra1 critters.png and extra2 bottom.png images, got:\n{}",
        sml
    );
    assert!(
        sml.contains("span: \"8\"") && sml.contains("span: \"4\""),
        "Expected .intro (span 8) + .sidebar (span 4) side-by-side grid, got:\n{}",
        sml
    );
    assert!(
        space_browser::parser::SmlParser::new(&sml).parse_document().is_ok(),
        "Converted Zen Garden 213 SML must parse cleanly:\n{}",
        sml
    );
}

#[test]
fn test_right_click_after_drag_select_never_crashes() {
    let ctx = egui::Context::default();
    space_browser::fonts::install_standard_fonts(&ctx);
    let mut ide = space_browser::ide::SpaceIdeWorkspace::default();
    ide.raw_sml = "space \"Test\" {\n    text \"Hello world from SpaceIDE code editor\"\n}\n".to_string();
    ide.reparse_ast();

    let viewport = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 800.0));
    // Frame 1: initial layout
    let _ = ctx.run(
        egui::RawInput {
            screen_rect: Some(viewport),
            ..Default::default()
        },
        |ctx| {
            let _ = ide.render_ui(ctx, false);
        },
    );

    // Drag-select inside the SML code editor (right panel around x=950, y=220..220)
    let drag_start = egui::pos2(950.0, 220.0);
    let drag_end = egui::pos2(1060.0, 220.0);
    let _ = ctx.run(
        egui::RawInput {
            screen_rect: Some(viewport),
            events: vec![
                egui::Event::PointerMoved(drag_start),
                egui::Event::PointerButton {
                    pos: drag_start,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            ..Default::default()
        },
        |ctx| {
            let _ = ide.render_ui(ctx, false);
        },
    );
    let _ = ctx.run(
        egui::RawInput {
            screen_rect: Some(viewport),
            events: vec![
                egui::Event::PointerMoved(drag_end),
                egui::Event::PointerButton {
                    pos: drag_end,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            ..Default::default()
        },
        |ctx| {
            let _ = ide.render_ui(ctx, false);
        },
    );

    // Now right-click (secondary press + release) on the selection
    let _ = ctx.run(
        egui::RawInput {
            screen_rect: Some(viewport),
            events: vec![
                egui::Event::PointerMoved(drag_end),
                egui::Event::PointerButton {
                    pos: drag_end,
                    button: egui::PointerButton::Secondary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
                egui::Event::PointerButton {
                    pos: drag_end,
                    button: egui::PointerButton::Secondary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            ..Default::default()
        },
        |ctx| {
            let _ = ide.render_ui(ctx, false);
        },
    );
    // Run two more frames while context menu is open
    for _ in 0..2 {
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(viewport),
                ..Default::default()
            },
            |ctx| {
                let _ = ide.render_ui(ctx, false);
            },
        );
    }
}

#[test]
fn test_all_zen_templates_have_top_navbar_and_parse_cleanly() {
    let templates = space_browser::zen_templates::build_zen_starter_templates();
    assert!(templates.len() >= 10, "Expected at least 10 Zen templates");
    for tpl in &templates {
        let ast = space_browser::parser::SmlParser::new(&tpl.sml)
            .parse_document()
            .unwrap_or_else(|e| panic!("Zen template '{}' failed to parse: {}", tpl.name, e));
        let has_navbar = ast.children.iter().any(|c| c.kind == "navbar");
        assert!(
            has_navbar,
            "Zen template '{}' must include a top navbar",
            tpl.name
        );
    }
}

#[test]
fn test_zen_sqlite_cms_templates_edit_second_page_live() {
    let assets = space_browser::zen_templates::ensure_zen_demo_assets();
    let templates = space_browser::zen_templates::build_zen_starter_templates();
    assert!(
        templates.len() >= 14,
        "Expected at least 14 Zen templates (including 4 new SQLite CMS demos), got {}",
        templates.len()
    );

    // Verify all 4 companion live second pages exist on disk and parse cleanly as SML
    for live_url in [
        &assets.bulletin_live_space,
        &assets.gallery_live_space,
        &assets.menu_live_space,
        &assets.releases_live_space,
    ] {
        let p = url::Url::parse(live_url)
            .expect("Live second page should be a valid file:// URL")
            .to_file_path()
            .expect("Live second page should resolve to a local path");
        assert!(p.is_file(), "Live second page must exist on disk: {:?}", p);
        let sml = std::fs::read_to_string(&p).expect("Should read live second page");
        assert!(
            space_browser::parser::SmlParser::new(&sml).parse_document().is_ok(),
            "Live second page {:?} must parse cleanly",
            p
        );
        assert!(
            sml.contains("zen_cms_demo.sqlite"),
            "Live second page {:?} must query zen_cms_demo.sqlite",
            p
        );
    }

    // Verify live SQLite UPDATE mutates zen_cms_demo.sqlite and is read back immediately
    let cfg = space_browser::sql_db::SqlConnectionConfig {
        driver: space_browser::sql_db::SqlDriver::Sqlite,
        connection_target: "zen_cms_demo.sqlite".into(),
        auth_token_or_user: String::new(),
        password: String::new(),
    };
    let update_res = space_browser::sql_db::execute_sql_query(
        &cfg,
        "UPDATE zen_pages SET title = 'Live Updated Bulletin Title' WHERE slug = 'bulletin';",
        None,
    );
    assert!(
        update_res.is_ok(),
        "SQLite UPDATE should succeed: {:?}",
        update_res.err()
    );
    let select_res = space_browser::sql_db::execute_sql_query(
        &cfg,
        "SELECT title FROM zen_pages WHERE slug = 'bulletin';",
        None,
    )
    .expect("SQLite SELECT should succeed");
    assert_eq!(
        select_res.rows.first().and_then(|r| r.first()).map(|s| s.as_str()),
        Some("Live Updated Bulletin Title"),
        "Second page SQLite query must reflect the updated title immediately"
    );
    // Restore clean seed title
    let _ = space_browser::sql_db::execute_sql_query(
        &cfg,
        "UPDATE zen_pages SET title = 'Kyoto Spatial Bulletin' WHERE slug = 'bulletin';",
        None,
    );
}

#[test]
fn test_battle_harden_all_css_zen_garden_homepage_designs() {
    let suite_dir = std::path::Path::new("/tmp/zg_suite");
    if !suite_dir.is_dir() {
        eprintln!("Skipping /tmp/zg_suite battle-hardening test (directory not present)");
        return;
    }

    let designs = [
        ("214", "Verde Moderna (Homepage)"),
        ("215", "A Robot Named Jimmy"),
        ("216", "Fountain Kiss"),
        ("217", "Screen Filler"),
        ("218", "Apothecary"),
        ("219", "Steel"),
        ("220", "Garments"),
        ("221", "Mid Century Modern"),
    ];

    let mut failures: Vec<String> = Vec::new();
    for (id, name) in designs {
        let html_path = suite_dir.join(format!("{}.html", id));
        let css_path = suite_dir.join(format!("{}.css", id));
        let raw_html = std::fs::read_to_string(&html_path)
            .unwrap_or_else(|e| panic!("Failed to read {:?}: {}", html_path, e));
        let raw_css = std::fs::read_to_string(&css_path)
            .unwrap_or_else(|e| panic!("Failed to read {:?}: {}", css_path, e));

        // Strip external <link rel="stylesheet"> so the test doesn't block on network in sandbox,
        // and inject the fetched stylesheet directly into <head>.
        let mut combined = raw_html.replace("rel=\"stylesheet\"", "rel=\"disabled-stylesheet\"");
        let style_tag = format!("<style>\n{}\n</style>\n</head>", raw_css);
        if combined.contains("</head>") {
            combined = combined.replacen("</head>", &style_tag, 1);
        } else {
            combined.push_str(&style_tag);
        }

        let base_url = format!("https://csszengarden.com/{}/", id);
        let started = std::time::Instant::now();
        let sml_res = space_browser::html_converter::try_convert_html_to_sml_with_base(
            &combined,
            Some(&base_url),
        );
        let elapsed_ms = started.elapsed().as_millis();

        match sml_res {
            Err(err) => {
                failures.push(format!("#{} ({}): conversion Err after {}ms: {}", id, name, elapsed_ms, err));
            }
            Ok(sml) => {
                let parsed = space_browser::parser::SmlParser::new(&sml).parse_document();
                match parsed {
                    Err(parse_err) => {
                        failures.push(format!(
                            "#{} ({}): SML strict parse FAILED ({}ms, {} bytes): {}",
                            id, name, elapsed_ms, sml.len(), parse_err
                        ));
                    }
                    Ok(ast) => {
                        let theme = space_browser::theme::SpaceTheme::from_ast(&ast);
                        let has_content = sml.contains("The Road to Enlightenment")
                            || sml.contains("So What is This About")
                            || sml.contains("enlightenment");
                        eprintln!(
                            "PASS #{} ({:24}) | {:4}ms | {:6} bytes | bg=#{:02x}{:02x}{:02x} | dark={} | content={}",
                            id,
                            name,
                            elapsed_ms,
                            sml.len(),
                            theme.background.r(),
                            theme.background.g(),
                            theme.background.b(),
                            theme.is_dark,
                            has_content
                        );
                        if !has_content {
                            failures.push(format!("#{} ({}): missing expected Zen Garden content", id, name));
                        }
                    }
                }
            }
        }
    }

    assert!(
        failures.is_empty(),
        "CSS Zen Garden battle-hardening failures:\n{}",
        failures.join("\n")
    );
}

















