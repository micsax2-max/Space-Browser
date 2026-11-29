use crate::image_cache::temp_media_cache_dir;
use crate::parser::SmlNode;
use eframe::egui::{self, Color32, RichText, Vec2};
use std::path::PathBuf;
use std::sync::OnceLock;

#[derive(Debug, Clone)]
pub struct ZenDemoAssets {
    pub lotus_png: String,
    pub wave_overlay_png: String,
    pub rollover_idle_png: String,
    pub rollover_hover_png: String,
    pub rollover_active_png: String,
    pub sparkle_gif: String,
    pub bulletin_live_space: String,
    pub gallery_live_space: String,
    pub menu_live_space: String,
    pub releases_live_space: String,
}

static DEMO_ASSETS: OnceLock<ZenDemoAssets> = OnceLock::new();

pub fn zen_assets_dir() -> PathBuf {
    temp_media_cache_dir().join("zen_assets")
}

/// Generates crisp built-in demo PNGs with real alpha transparency and a real multi-frame animated `.gif`
/// inside `temp_media_cache_dir()` (in a `zen_assets/` subfolder so cache pruning never evicts them),
/// ensuring beginners can immediately preview transparent PNGs, rollover image swaps, and animated GIFs!
pub fn ensure_zen_demo_assets() -> &'static ZenDemoAssets {
    DEMO_ASSETS.get_or_init(|| {
        let dir = zen_assets_dir();
        let _ = std::fs::create_dir_all(&dir);

        let lotus_path = dir.join("zen_lotus_alpha.png");
        if !lotus_path.is_file() {
            write_lotus_sticker_png(&lotus_path);
        }

        let wave_path = dir.join("zen_overlay_filigree.png");
        if !wave_path.is_file() {
            write_banner_overlay_png(&wave_path);
        }

        let idle_path = dir.join("zen_rollover_idle.png");
        let hover_path = dir.join("zen_rollover_hover.png");
        let active_path = dir.join("zen_rollover_active.png");
        if !idle_path.is_file() || !hover_path.is_file() || !active_path.is_file() {
            write_rollover_button_png(&idle_path, [18, 38, 64], [56, 189, 248], false);
            write_rollover_button_png(&hover_path, [48, 28, 88], [244, 114, 182], true);
            write_rollover_button_png(&active_path, [16, 62, 58], [52, 211, 153], true);
        }

        let gif_path = dir.join("zen_orbit_pulse.gif");
        if !gif_path.is_file() {
            write_animated_orb_gif(&gif_path);
        }

        let db_path = std::env::temp_dir().join("zen_cms_demo.sqlite");
        if !db_path.exists() {
            let _ = crate::sql_db::create_or_seed_zen_cms_sqlite(&db_path);
        }

        let bulletin_live_path = dir.join("zen_bulletin_live.space");
        let gallery_live_path = dir.join("zen_gallery_live.space");
        let menu_live_path = dir.join("zen_menu_live.space");
        let releases_live_path = dir.join("zen_releases_live.space");

        write_live_sqlite_reader_page(
            &bulletin_live_path,
            "Kyoto Spatial Bulletin — Live Reader",
            "KYOTO BULLETIN // LIVE SQLITE PAGE",
            "bulletin",
            "dark",
            "#09131f",
            "rgba(15, 29, 46, 0.90)",
            "#38bdf8",
            "#e0f2fe",
            "Live Bulletin Header & Copy",
            "Published Community Dispatches",
        );
        write_live_sqlite_reader_page(
            &gallery_live_path,
            "Autumn Light Exhibition — Live Gallery",
            "AUTUMN LIGHT // LIVE EXHIBITION PAGE",
            "gallery_exhibit",
            "dark",
            "#120f0c",
            "rgba(28, 23, 18, 0.92)",
            "#d4af37",
            "#fef3c7",
            "Curatorial Exhibition Overview",
            "Curated Plates & Catalogue Entries",
        );
        write_live_sqlite_reader_page(
            &menu_live_path,
            "Roastery & Tea Bar — Live Menu Board",
            "ROASTERY & TEA BAR // LIVE MENU",
            "menu_board",
            "light",
            "#f8f4ec",
            "#ffffff",
            "#b45309",
            "#1c1917",
            "Today's Counter Announcement",
            "Live Daily Specials & Menu Items",
        );
        write_live_sqlite_reader_page(
            &releases_live_path,
            "Starship OS — Live Mission Log",
            "STARSHIP OS // LIVE STATUS PAGE",
            "release_notes",
            "dark",
            "#060d12",
            "rgba(11, 22, 30, 0.92)",
            "#22c55e",
            "#ecfdf5",
            "Current Mission Status Banner",
            "Live Deployment & Changelog Feed",
        );

        let to_file_url = |p: &PathBuf| {
            url::Url::from_file_path(p)
                .map(|u| u.to_string())
                .unwrap_or_else(|_| p.display().to_string())
        };

        ZenDemoAssets {
            lotus_png: lotus_path.display().to_string(),
            wave_overlay_png: wave_path.display().to_string(),
            rollover_idle_png: idle_path.display().to_string(),
            rollover_hover_png: hover_path.display().to_string(),
            rollover_active_png: active_path.display().to_string(),
            sparkle_gif: gif_path.display().to_string(),
            bulletin_live_space: to_file_url(&bulletin_live_path),
            gallery_live_space: to_file_url(&gallery_live_path),
            menu_live_space: to_file_url(&menu_live_path),
            releases_live_space: to_file_url(&releases_live_path),
        }
    })
}

#[allow(clippy::too_many_arguments)]
fn write_live_sqlite_reader_page(
    dest: &PathBuf,
    page_title: &str,
    nav_brand: &str,
    slug: &str,
    mode: &str,
    bg: &str,
    surface: &str,
    accent: &str,
    text_primary: &str,
    header_table_title: &str,
    entries_table_title: &str,
) {
    let sml = format!(
        r##"space "{page_title}" (version: "0.9.0", author: "SQLite Live Reader", hide_title_banner: true) {{
    @theme {{
        mode: {mode}
        background: {bg}
        surface: {surface}
        text_primary: {text_primary}
        text_muted: #94a3b8
        accent: {accent}
        border: rgba(148, 163, 184, 0.28)
        font_heading: helvetica
        font_body: system-ui
        font_mono: consolas
    }}

    navbar "{nav_brand}" (href: "#top", full_width: true) {{
        nav_link "Live Feed" (href: "#top")
        nav_link "SpacePages" (href: "space://spacelist.space")
        nav_link "Home" (href: "space://home.space")
    }}

    grid (columns: 12, gap: 18px) {{
        panel "{header_table_title}" (span: 12, padding: 20px) {{
            headline: "Powered Live by zen_cms_demo.sqlite (slug: '{slug}')"
            status: "Changes saved in the companion Zen SQLite Editor appear here immediately (click Back in browser to keep editing)"
            sql_table "{header_table_title}" (driver: "sqlite", db: "zen_cms_demo.sqlite", query: "SELECT title, subtitle, body, status, updated_at FROM zen_pages WHERE slug = '{slug}';")
        }}

        panel "{entries_table_title}" (span: 12, padding: 20px) {{
            headline: "Live SQLite Records"
            sql_table "{entries_table_title}" (driver: "sqlite", db: "zen_cms_demo.sqlite", query: "SELECT id, author, headline, message, category, created_at FROM zen_entries WHERE page_slug = '{slug}' ORDER BY id DESC LIMIT 12;")
        }}
    }}
}}
"##
    );
    let _ = std::fs::write(dest, sml);
}

fn write_lotus_sticker_png(dest: &PathBuf) {
    let w = 140u32;
    let h = 140u32;
    let mut rgba = vec![0u8; (w * h * 4) as usize];
    let cx = w as f32 * 0.5;
    let cy = h as f32 * 0.54;
    for y in 0..h {
        for x in 0..w {
            let dx = x as f32 - cx;
            let dy = y as f32 - cy;
            let r = (dx * dx + dy * dy).sqrt();
            let ang = dy.atan2(dx);
            // 8-petal botanical lotus silhouette with true transparent background (alpha = 0 outside petals)
            let petal_r = 34.0 + 22.0 * (ang * 4.0).cos().abs();
            let idx = ((y * w + x) * 4) as usize;
            if r <= petal_r {
                let t = (r / petal_r).clamp(0.0, 1.0);
                let edge_aa = ((petal_r - r) * 1.4).clamp(0.0, 1.0);
                rgba[idx] = (244.0 * (1.0 - t * 0.35) + 56.0 * t) as u8;
                rgba[idx + 1] = (114.0 * (1.0 - t * 0.2) + 189.0 * t * 0.7) as u8;
                rgba[idx + 2] = (182.0 * (1.0 - t * 0.15) + 248.0 * t * 0.8) as u8;
                rgba[idx + 3] = (238.0 * edge_aa) as u8;
            } else if (r - 58.0).abs() < 2.2 {
                let aa = (1.0 - (r - 58.0).abs() / 2.2).clamp(0.0, 1.0);
                rgba[idx] = 212;
                rgba[idx + 1] = 175;
                rgba[idx + 2] = 55;
                rgba[idx + 3] = (210.0 * aa) as u8;
            }
        }
    }
    let _ = image::save_buffer_with_format(
        dest,
        &rgba,
        w,
        h,
        image::ColorType::Rgba8,
        image::ImageFormat::Png,
    );
}

fn write_banner_overlay_png(dest: &PathBuf) {
    let w = 640u32;
    let h = 180u32;
    let mut rgba = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        let fy = y as f32 / h as f32;
        for x in 0..w {
            let fx = x as f32 / w as f32;
            let wave1 = 0.72 + 0.10 * (fx * std::f32::consts::TAU * 2.0).sin();
            let wave2 = 0.80 + 0.08 * (fx * std::f32::consts::TAU * 3.0 + 1.1).cos();
            let idx = ((y * w + x) * 4) as usize;
            let d1 = (fy - wave1).abs();
            let d2 = (fy - wave2).abs();
            if d1 < 0.018 {
                let a = ((1.0 - d1 / 0.018) * 185.0) as u8;
                rgba[idx] = 125;
                rgba[idx + 1] = 211;
                rgba[idx + 2] = 252;
                rgba[idx + 3] = a;
            } else if d2 < 0.014 {
                let a = ((1.0 - d2 / 0.014) * 165.0) as u8;
                rgba[idx] = 250;
                rgba[idx + 1] = 204;
                rgba[idx + 2] = 21;
                rgba[idx + 3] = a;
            }
        }
    }
    let _ = image::save_buffer_with_format(
        dest,
        &rgba,
        w,
        h,
        image::ColorType::Rgba8,
        image::ImageFormat::Png,
    );
}

fn write_rollover_button_png(dest: &PathBuf, bg: [u8; 3], glow: [u8; 3], bright_spark: bool) {
    let w = 260u32;
    let h = 76u32;
    let mut rgba = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        let fy = y as f32 / h as f32;
        for x in 0..w {
            let fx = x as f32 / w as f32;
            // Rounded pill mask with true alpha corners
            let rx = if x < 16 {
                16.0 - x as f32
            } else if x > w - 17 {
                x as f32 - (w - 17) as f32
            } else {
                0.0
            };
            let ry = if y < 16 {
                16.0 - y as f32
            } else if y > h - 17 {
                y as f32 - (h - 17) as f32
            } else {
                0.0
            };
            let corner_d = (rx * rx + ry * ry).sqrt();
            if corner_d > 16.0 {
                continue;
            }
            let edge_aa = (16.5 - corner_d).clamp(0.0, 1.0);
            let border = corner_d > 13.5 || x < 3 || x >= w - 3 || y < 3 || y >= h - 3;
            let idx = ((y * w + x) * 4) as usize;
            if border {
                rgba[idx] = glow[0];
                rgba[idx + 1] = glow[1];
                rgba[idx + 2] = glow[2];
                rgba[idx + 3] = (245.0 * edge_aa) as u8;
            } else {
                let sheen = if bright_spark {
                    ((1.0 - fy) * 0.42 + (fx * 6.28).sin().abs() * 0.18).clamp(0.0, 0.55)
                } else {
                    ((1.0 - fy) * 0.20).clamp(0.0, 0.25)
                };
                rgba[idx] = (bg[0] as f32 * (1.0 - sheen) + glow[0] as f32 * sheen) as u8;
                rgba[idx + 1] = (bg[1] as f32 * (1.0 - sheen) + glow[1] as f32 * sheen) as u8;
                rgba[idx + 2] = (bg[2] as f32 * (1.0 - sheen) + glow[2] as f32 * sheen) as u8;
                rgba[idx + 3] = (236.0 * edge_aa) as u8;
            }
        }
    }
    let _ = image::save_buffer_with_format(
        dest,
        &rgba,
        w,
        h,
        image::ColorType::Rgba8,
        image::ImageFormat::Png,
    );
}

fn write_animated_orb_gif(dest: &PathBuf) {
    use image::codecs::gif::{GifEncoder, Repeat};
    use image::{Delay, Frame, RgbaImage};

    let Ok(file) = std::fs::File::create(dest) else {
        return;
    };
    let mut encoder = GifEncoder::new(file);
    let _ = encoder.set_repeat(Repeat::Infinite);

    let w = 96u32;
    let h = 96u32;
    let total_frames = 8u32;
    for f_idx in 0..total_frames {
        let phase = (f_idx as f32 / total_frames as f32) * std::f32::consts::TAU;
        let mut img = RgbaImage::new(w, h);
        let cx = w as f32 * 0.5;
        let cy = h as f32 * 0.5;
        let orb_x = cx + 22.0 * phase.cos();
        let orb_y = cy + 22.0 * phase.sin();
        let orb2_x = cx - 22.0 * phase.cos();
        let orb2_y = cy - 22.0 * phase.sin();

        for y in 0..h {
            for x in 0..w {
                let dx = x as f32 - cx;
                let dy = y as f32 - cy;
                let dist_c = (dx * dx + dy * dy).sqrt();
                let d1 = ((x as f32 - orb_x).powi(2) + (y as f32 - orb_y).powi(2)).sqrt();
                let d2 = ((x as f32 - orb2_x).powi(2) + (y as f32 - orb2_y).powi(2)).sqrt();

                let px = if d1 < 10.5 {
                    image::Rgba([56, 189, 248, 255])
                } else if d2 < 9.5 {
                    image::Rgba([244, 114, 182, 255])
                } else if (dist_c - 22.0).abs() < 1.8 {
                    image::Rgba([212, 175, 55, 220])
                } else if dist_c < 9.0 + 2.5 * phase.sin() {
                    image::Rgba([168, 85, 247, 245])
                } else if dist_c < 42.0 {
                    image::Rgba([11, 16, 30, 255])
                } else {
                    image::Rgba([11, 16, 30, 0])
                };
                img.put_pixel(x, y, px);
            }
        }
        let frame = Frame::from_parts(img, 0, 0, Delay::from_numer_denom_ms(110, 1));
        let _ = encoder.encode_frame(frame);
    }
}

#[derive(Debug, Clone)]
pub struct ZenStarterTemplate {
    pub id: &'static str,
    pub name: &'static str,
    pub subtitle: &'static str,
    pub sml: String,
}

pub fn build_zen_starter_templates() -> Vec<ZenStarterTemplate> {
    let assets = ensure_zen_demo_assets();
    let lotus = assets.lotus_png.replace('\\', "/");
    let wave = assets.wave_overlay_png.replace('\\', "/");
    let btn_idle = assets.rollover_idle_png.replace('\\', "/");
    let btn_hov = assets.rollover_hover_png.replace('\\', "/");
    let btn_act = assets.rollover_active_png.replace('\\', "/");
    let orb_gif = assets.sparkle_gif.replace('\\', "/");

    let _ = wave;
    vec![
        ZenStarterTemplate {
            id: "kyoto_botanical",
            name: "🌸 1. Kyoto Botanical Garden (Zen Classic)",
            subtitle: "Inspired by CSS Zen Garden's iconic Japanese parchment, top menu bar, multi-image timed slideshow banner, transparent PNG lotus cutout & pictorial rollover buttons.",
            sml: format!(
                r##"space "The Beauty of Spatial Design — Kyoto Garden" (version: "0.9.0", author: "Edit Me", hide_title_banner: true, hide_author: true, hide_theme_icon: true) {{
    @theme {{
        mode: light
        background: #f5f0e6
        surface: rgba(255, 252, 245, 0.94)
        text_primary: #292524
        text_muted: #57534e
        accent: #b45309
        border: rgba(180, 83, 9, 0.26)
        font_heading: georgia
        font_body: system-ui
        font_mono: consolas
    }}

    @state {{
        chapter: "enlightenment"
    }}

    navbar "KYOTO BOTANICAL GARDEN // ZEN ARCHIVE" (href: "#chapter=enlightenment") {{
        nav_link "I. Enlightenment" (set: "chapter=enlightenment")
        nav_link "II. Philosophy" (set: "chapter=about")
        nav_link "III. Participation" (set: "chapter=participate")
        nav_link "SpacePages" (href: "space://spacelist.space")
    }}

    banner "" (src: "media/Spatial_design_drawing_equipment_b06568f0.jpg", images: "media/Spatial_design_drawing_equipment_b06568f0.jpg, media/space-code-on-paper.jpeg, media/an_architect_58252142.jpg", interval: 4s, radius: 14px, dim: 0.0, full_resolution: true) {{}}

    row (gap: 14px, align: center) {{
        sticker "Botanical Seal" (src: "{lotus}", width: 88px, height: 88px)
        rollover_button "I. Road to Enlightenment" (src: "{btn_idle}", hover_src: "{btn_hov}", active_src: "{btn_act}", set: "chapter=enlightenment", width: 225px, height: 58px, radius: 14px, color: "#f8fafc")
        rollover_button "II. So What Is This About?" (src: "{btn_idle}", hover_src: "{btn_hov}", active_src: "{btn_act}", set: "chapter=about", width: 225px, height: 58px, radius: 14px, color: "#f8fafc")
        rollover_button "III. Participation & Art" (src: "{btn_idle}", hover_src: "{btn_hov}", active_src: "{btn_act}", set: "chapter=participate", width: 225px, height: 58px, radius: 14px, color: "#f8fafc")
    }}

    grid (columns: 12, gap: 18px) {{
        card "The Road to Spatial Enlightenment" (span: 8, padding: 24px, border_left_width: 5px, border_left_color: "#b45309") {{
            "Littering a dark and dreary road lay the past relics of browser-specific tags, incompatible DOM trees, and sprawling stylesheets."
            "Today, SpaceBrowser & SpaceIDE let visual artists compose directly with full-resolution banners, alpha-channel PNG stickers, animated GIFs, rollover buttons, and inline video — rendered straight on the GPU."

            image "Spatial Code Parchment" (src: "media/space-code-on-paper.jpeg", radius: 10px, full_resolution: true)

            blockquote (cite: "Adapted from the CSS Zen Garden Manifesto — Ready for Your Own Words") {{
                "Visual harmony is achieved when photography, transparent illustration, and crisp typography share one clean spatial canvas."
            }}
        }}

        panel "Select a Design Plate" (span: 4, badge: "ZEN ARCHIVE", padding: 20px) {{
            "Replace any picture path in the Inspector or right-hand SML editor to make this theme uniquely yours:"
            ul {{
                li {{ "🖼 Top Banner: JPEG or PNG + optional transparent overlay" }}
                li {{ "✨ Sticker: Transparent PNG cutout with zero background box" }}
                li {{ "🔘 Rollover Buttons: Normal + Hover + Active pictures" }}
            }}
            image "Studio Architect" (src: "media/an_architect_58252142.jpg", radius: 8px)
            gif "Living Zen Pulse" (src: "{orb_gif}", width: 84px, height: 84px, align: "center")
        }}
    }}
}}
"##
            ),
        },
        ZenStarterTemplate {
            id: "tranquille_glass",
            name: "🌊 2. Tranquille Horizon & Frosted Glass",
            subtitle: "Inspired by CSS Zen Garden's 'Tranquille' — serene sea-glass cards floating alongside panoramic photography and animated accents.",
            sml: format!(
                r##"space "Tranquille Horizon — Visual Showcase" (version: "0.9.0", author: "Edit Me", hide_title_banner: true) {{
    @theme {{
        mode: dark
        background: #0c1926
        surface: rgba(18, 38, 58, 0.80)
        text_primary: #e0f2fe
        text_muted: #93c5fd
        accent: #38bdf8
        border: rgba(56, 189, 248, 0.34)
        font_heading: optima
        font_body: helvetica
        font_mono: consolas
    }}

    navbar "TRANQUILLE HORIZON // GLASS SHOWCASE" (href: "#gallery") {{
        nav_link "Gallery" (href: "#gallery")
        nav_link "Cinema" (href: "#cinema")
        nav_link "SpacePages" (href: "space://spacelist.space")
    }}

    banner "" (src: "media/Spatial_design_drawing_equipment_06705311_2K.jpg", radius: 16px, dim: 0.0, full_resolution: true) {{}}

    grid (columns: 12, gap: 18px) {{
        panel "Visual Navigation" (span: 4, padding: 18px, align: center) {{
            sticker "Lotus Cutout" (src: "{lotus}", width: 108px, height: 108px, align: "center")
            "Hover over each pictorial button below to see the live rollover swap:"
            rollover_button "Explore Gallery" (src: "media/high-res-coastal-study.jpeg", hover_src: "media/frozen-world.jpeg", href: "#gallery", width: 230px, height: 64px, radius: 12px, color: "#ffffff")
            rollover_button "Watch Motion" (src: "media/comet-2-suns.jpeg", hover_src: "media/galaxy_5.jpg", href: "#cinema", width: 230px, height: 64px, radius: 12px, color: "#ffffff")
        }}

        card "So What Is This About?" (span: 8, id: "gallery", padding: 24px) {{
            "Graphic artists often think in pictures first: a dramatic banner across the top, translucent glass cards, custom-drawn rollover buttons, and subtle motion."
            "Every block in this template can be dragged, centered with 'Hold Middle', or switched to Full Resolution in SpaceIDE."

            row (gap: 14px, align: center) {{
                image "Plate I — Coastal Study" (src: "media/high-res-coastal-study.jpeg", width: 210px, radius: 10px)
                image "Plate II — Frozen World" (src: "media/frozen-world.jpeg", width: 210px, radius: 10px)
                gif "Animated Accent" (src: "{orb_gif}", width: 92px, height: 92px)
            }}
        }}
    }}
}}
"##
            ),
        },
        ZenStarterTemplate {
            id: "vintage_poster",
            name: "📜 3. Vintage Poster & Editorial Plates",
            subtitle: "Inspired by CSS Zen Garden's 'Apothecary' & 'Garments' poster layouts — centered 'Hold Middle' composition with rich picture plates.",
            sml: format!(
                r##"space "Editorial Poster Plates" (version: "0.9.0", author: "Edit Me", hide_title_banner: true) {{
    @theme {{
        mode: dark
        background: #14110f
        surface: rgba(31, 26, 22, 0.94)
        text_primary: #fef3c7
        text_muted: #d6d3d1
        accent: #f59e0b
        border: rgba(245, 158, 11, 0.35)
        font_heading: palatino
        font_body: georgia
        font_mono: consolas
    }}

    navbar "ATELIER EXHIBITION // POSTER PLATES" (href: "#top") {{
        nav_link "Exhibition" (href: "#top")
        nav_link "Conservatory" (href: "space://conservatory.space")
        nav_link "SpacePages" (href: "space://spacelist.space")
    }}

    card "ATELIER EXHIBITION NO. 09" (span: 12, lock_middle: true, position: "center", max_width: 880px, padding: 26px, align: center) {{
        banner "" (src: "media/Banner_displaying_graphic_web_re…_41fff6c9.jpg", radius: 12px, dim: 0.0, full_resolution: true) {{}}

        row (gap: 16px, align: center) {{
            rollover_button "Plate I — Cosmos" (src: "{btn_idle}", hover_src: "{btn_hov}", active_src: "{btn_act}", href: "#plates", width: 210px, height: 56px, radius: 10px, color: "#fef3c7")
            sticker "Atelier Emblem" (src: "{lotus}", width: 78px, height: 78px)
            rollover_button "Plate II — Cinema" (src: "{btn_idle}", hover_src: "{btn_hov}", active_src: "{btn_act}", href: "#film", width: 210px, height: 56px, radius: 10px, color: "#fef3c7")
        }}

        divider

        grid (columns: 12, gap: 16px) {{
            panel "Plate I — Deep Field" (span: 6, id: "plates", padding: 16px) {{
                image "Deep Field" (src: "media/nebula.jpeg", radius: 8px, full_resolution: true)
                "High-resolution JPEG photography paired with classic Palatino & Georgia book typography."
            }}
            panel "Plate II — Nebula Study" (span: 6, padding: 16px) {{
                image "Nebula Study" (src: "media/nebula2.jpeg", radius: 8px, full_resolution: true)
                "Swap these plates with your own illustrations, album covers, or architectural photography."
            }}
        }}
    }}
}}
"##
            ),
        },
        ZenStarterTemplate {
            id: "cosmic_motion_zine",
            name: "🌌 4. Cosmic Motion Zine (Banner + GIF + Inline Video)",
            subtitle: "Full multimedia showcase combining top navigation bar, multi-image timed slideshow banner, transparent PNG sticker, animated GIF loop, pictorial rollovers & inline 1080p MP4 video!",
            sml: format!(
                r##"space "Cosmic Motion Zine" (version: "0.9.0", author: "Edit Me", hide_title_banner: true, hide_author: true, hide_theme_icon: true) {{
    @theme {{
        mode: dark
        background: #060913
        surface: rgba(13, 20, 38, 0.90)
        text_primary: #f1f5f9
        text_muted: #94a3b8
        accent: #38bdf8
        border: rgba(56, 189, 248, 0.32)
        font_heading: futura
        font_body: system-ui
        font_mono: consolas
    }}

    navbar "COSMIC MOTION STUDIO // ISSUE 04" (href: "#motion_stage") {{
        nav_link "🎬 Inline Cinema" (href: "#motion_stage")
        nav_link "🖼 Picture Grid" (href: "#pic_grid")
        nav_link "Conservatory" (href: "space://conservatory.space")
        nav_link "SpacePages" (href: "space://spacelist.space")
    }}

    banner "" (src: "media/Cosmic_Motion_Studio_banner_plan…_707b5b4c.jpg", images: "media/Cosmic_Motion_Studio_banner_plan…_707b5b4c.jpg, media/comet-2-suns.jpeg, media/frozen-world.jpeg, media/nebula.jpeg", interval: 3.5s, radius: 14px, dim: 0.0, full_resolution: true) {{}}

    row (gap: 14px, align: center) {{
        gif "Pulsar GIF" (src: "{orb_gif}", width: 76px, height: 76px)
        rollover_button "🎬 Jump to Inline Video" (src: "media/comet-2-suns.jpeg", hover_src: "media/large-red-star.jpeg", href: "#motion_stage", width: 230px, height: 60px, radius: 12px, color: "#ffffff")
        rollover_button "🖼 Jump to Picture Grid" (src: "media/nebula.jpeg", hover_src: "media/nebula2.jpeg", href: "#pic_grid", width: 230px, height: 60px, radius: 12px, color: "#ffffff")
        sticker "Transparent Cutout" (src: "{lotus}", width: 76px, height: 76px)
    }}

    card "🎬 Inline Atmospheric Video Stage" (span: 12, id: "motion_stage", padding: 20px) {{
        "Inline MP4 video plays right inside your page layout with autoplay, seamless looping, or full transport controls:"
        video "Galaxy Rotating 1080p" (src: "media/galaxy_rotating_1080p.mp4", poster: "media/Cosmic_Motion_Studio_banner_plan…_707b5b4c.jpg", autoplay: true, loop: true, muted: true, controls: true, height: 340px, caption: "Inline video element — replace src with any local or remote .mp4")
    }}

    grid (columns: 12, gap: 16px) {{
        card "JPEG Photography" (span: 4, id: "pic_grid", padding: 16px) {{
            image "Binary Suns & Comet" (src: "media/comet-2-suns.jpeg", radius: 10px)
            "Crisp aspect-preserving framing that scales cleanly at any window size."
        }}
        card "PNG With Transparency" (span: 4, padding: 16px, align: center) {{
            sticker "Floating Lotus PNG" (src: "{lotus}", width: 120px, height: 120px, align: "center")
            "True alpha channel — zero boxy background behind your artwork!"
        }}
        card "Fun GIF Animations" (span: 4, padding: 16px, align: center) {{
            gif "HTML to Space Code GIF" (src: "media/html-to-space-code-animation.gif", width: 180px, height: 102px, align: "center")
            "Multi-frame .gif animations loop live with frame-accurate timing!"
        }}
    }}
}}
"##
            ),
        },
        ZenStarterTemplate {
            id: "beginner_three_step",
            name: "🌱 5. Beginner 3-Step Picture Website (Super Simple Starter)",
            subtitle: "Clean, easy-to-read starter template designed for beginners — includes a top menu bar and a multi-image timed slideshow banner!",
            sml: format!(
                r##"space "My First Picture Website" (version: "0.9.0", author: "Your Name", hide_title_banner: true, hide_author: true, hide_theme_icon: true) {{
    @theme {{
        mode: dark
        background: #0b1020
        surface: rgba(19, 28, 49, 0.92)
        text_primary: #f8fafc
        text_muted: #cbd5e1
        accent: #60a5fa
        border: rgba(96, 165, 250, 0.30)
        font_heading: helvetica
        font_body: system-ui
        font_mono: consolas
    }}

    // TOP MENU BAR: Clean navigation bar at the very top (no page title / author / light-dark clutter)
    navbar "MY PICTURE WEBSITE" (href: "#top") {{
        nav_link "Home" (href: "#top")
        nav_link "Video & Photos" (href: "#my_video")
        nav_link "SpacePages" (href: "space://spacelist.space")
    }}

    // STEP 1: Your Main Top Banner Picture — cycles through multiple images every 4 seconds!
    banner "" (src: "media/Banner_with_text_and_room_46af7920.jpg", images: "media/Banner_with_text_and_room_46af7920.jpg, media/high-res-coastal-study.jpeg, media/comet-2-suns.jpeg", interval: 4s, radius: 14px, dim: 0.0, full_resolution: true) {{}}

    // STEP 2: Pictorial Rollover Buttons + Transparent PNG Sticker + Fun GIF
    card "Step 2: Add Pictorial Buttons, Transparent PNGs & Fun GIFs" (span: 12, lock_middle: true, position: "center", max_width: 860px, padding: 22px, align: center) {{
        "Move your mouse over the buttons below — each button swaps between two pictures!"
        row (gap: 16px, align: center) {{
            sticker "My PNG Logo" (src: "{lotus}", width: 84px, height: 84px)
            rollover_button "My Gallery" (src: "{btn_idle}", hover_src: "{btn_hov}", active_src: "{btn_act}", href: "#my_video", width: 200px, height: 56px, radius: 12px, color: "#ffffff")
            rollover_button "About Me" (src: "{btn_idle}", hover_src: "{btn_hov}", active_src: "{btn_act}", href: "mailto:hello@example.com", width: 200px, height: 56px, radius: 12px, color: "#ffffff")
            gif "Fun GIF" (src: "media/html-to-space-code-animation.gif", width: 112px, height: 64px)
        }}
    }}

    // STEP 3: Inline Video or Photo Showcase
    card "Step 3: Inline Video & Photo Story" (span: 12, id: "my_video", lock_middle: true, position: "center", max_width: 860px, padding: 22px) {{
        "Drop an .mp4 video or high-resolution photos right into your card:"
        video "Featured Clip" (src: "media/galaxy_rotating_1080p.mp4", poster: "media/Banner_with_text_and_room_46af7920.jpg", autoplay: false, loop: true, muted: false, controls: true, height: 300px)
    }}
}}
"##
            ),
        },
        ZenStarterTemplate {
            id: "swiss_bauhaus_editorial",
            name: "📐 6. Swiss Bauhaus Asymmetric Editorial Grid",
            subtitle: "Design Technique: Asymmetric 4/8 & 3/6/3 modular grid with bold typographic hierarchy, left-rule pull quotes, and custom hover/selected button color states.",
            sml: format!(
                r##"space "Swiss Bauhaus Asymmetric Editorial" (version: "0.9.0", author: "Edit Me", hide_title_banner: true) {{
    @theme {{
        mode: light
        background: #f4f1ea
        surface: #ffffff
        text_primary: #111827
        text_muted: #4b5563
        accent: #dc2626
        border: rgba(17, 24, 39, 0.22)
        font_heading: helvetica
        font_body: system-ui
        font_mono: consolas
    }}

    @state {{
        issue_filter: "manifesto"
    }}

    navbar "SWISS BAUHAUS // ISSUE NO. 14" (href: "#top") {{
        nav_link "Manifesto" (set: "issue_filter=manifesto")
        nav_link "Architecture" (set: "issue_filter=architecture")
        nav_link "Typography" (set: "issue_filter=typography")
        nav_link "SpacePages" (href: "space://spacelist.space")
    }}

    banner "" (src: "media/Spatial_design_drawing_equipment_b06568f0.jpg", radius: 6px, dim: 0.0, full_resolution: true) {{}}

    row (gap: 10px, align: left) {{
        button "01 / MANIFESTO" (set: "issue_filter=manifesto", background: "#111827", color: "#f8fafc", hover_background: "#dc2626", hover_color: "#ffffff", active_background: "#b91c1c", active_color: "#fef2f2", radius: 4px)
        button "02 / ARCHITECTURE" (set: "issue_filter=architecture", background: "#e5e7eb", color: "#111827", hover_background: "#dc2626", hover_color: "#ffffff", active_background: "#111827", active_color: "#ffffff", radius: 4px)
        button "03 / TYPOGRAPHY" (set: "issue_filter=typography", background: "#e5e7eb", color: "#111827", hover_background: "#2563eb", hover_color: "#ffffff", active_background: "#1d4ed8", active_color: "#ffffff", radius: 4px)
    }}

    grid (columns: 12, gap: 18px) {{
        panel "ISSUE NO. 14 — ZÜRICH / BASEL" (span: 4, padding: 20px, border_left_width: 6px, border_left_color: "#dc2626") {{
            headline: "Asymmetric Modular Balance"
            status: "4-Column Sidebar + 8-Column Lead Essay"
            "In Swiss International Style, tension and clarity emerge from asymmetric column pairings (4/12 paired against 8/12) rather than static symmetry."
            sticker "Geometric Cutout" (src: "{lotus}", width: 96px, height: 96px, align: "center")
        }}

        card "The New Spatial Typography & Grid Discipline" (span: 8, padding: 24px) {{
            headline: "Form Follows Spatial Function"
            status: "Click any heading or paragraph on the canvas to type directly inline"
            "Every column span in SpaceBrowser snaps deterministically to the 12-column mathematical grid. By pairing a narrow 4-column index rail with an 8-column editorial canvas, long-form reading stays comfortable while key metadata remains anchored in view."
            blockquote (cite: "Josef Müller-Brockmann — Grid Systems in Graphic Design") {{
                "The grid is an organizational system that makes content easier to comprehend and gives visual form a coherent architectural rhythm."
            }}
            image "Architectural Study" (src: "media/an_architect_58252142.jpg", radius: 4px, full_resolution: true)
        }}

        card "01. Proportion" (span: 3, padding: 18px) {{
            "Mathematical ratios between heading scale, column width, and negative space."
        }}
        card "02. Contrast & Color States" (span: 6, padding: 18px) {{
            "Buttons support explicit normal, mouse-over (hover_color / hover_background), and selected (active_color / active_background) palettes."
        }}
        card "03. Direct Canvas Editing" (span: 3, padding: 18px) {{
            "Click any card title, heading, or paragraph in SpaceIDE to edit text live on the page."
        }}
    }}
}}
"##
            ),
        },
        ZenStarterTemplate {
            id: "split_compare_restoration_lab",
            name: "🔬 7. Interactive Before/After Restoration Lab (Split-Compare)",
            subtitle: "Design Technique: Interactive `mode: split_compare` wipe-slider gallery for comparing Before/After plates side-by-side with technical inspection tables.",
            sml: format!(
                r##"space "Archival Before & After Restoration Lab" (version: "0.9.0", author: "Edit Me", hide_title_banner: true) {{
    @theme {{
        mode: dark
        background: #080b11
        surface: rgba(16, 22, 34, 0.92)
        text_primary: #f1f5f9
        text_muted: #94a3b8
        accent: #38bdf8
        border: rgba(56, 189, 248, 0.32)
        font_heading: futura
        font_body: system-ui
        font_mono: consolas
    }}

    navbar "ARCHIVAL RESTORATION LAB // SPLIT-COMPARE" (href: "#top") {{
        nav_link "Plates" (href: "#top")
        nav_link "Conservatory" (href: "space://conservatory.space")
        nav_link "SpacePages" (href: "space://spacelist.space")
    }}

    banner "" (src: "media/Banner_displaying_graphic_web_re…_41fff6c9.jpg", radius: 12px, dim: 0.0, full_resolution: true) {{}}

    grid (columns: 12, gap: 18px) {{
        gallery "Interactive Before / After Split-Slider Comparison" (span: 8, mode: "split_compare", padding: 20px) {{
            item "Plate I — Deep-Space Nebula vs. Stellar Core Grading" (before: "media/nebula.jpeg", after: "media/nebula2.jpeg", caption: "Drag the slider below the plate left and right to wipe between the Before and After exposures in real time.", full_resolution: true) {{
                "Use mode: split_compare on any gallery item with before: and after: picture paths to give visitors an interactive optical wipe slider."
            }}
        }}

        panel "Optical Grading & Plate Telemetry" (span: 4, padding: 20px) {{
            headline: "Split-Compare Technique"
            status: "Zero-JS GPU UV Clipping"
            "Photographers, retouchers, and visual artists use Before/After split sliders to showcase color grading, archival restoration, and 3D render passes."
            table {{
                caption "Plate Restoration Metrics"
                thead {{
                    tr {{
                        th "Parameter"
                        th "Before"
                        th "After"
                    }}
                }}
                tbody {{
                    tr {{
                        td {{ "Dynamic Range" }}
                        td {{ "8.4 EV" }}
                        td {{ "14.2 EV" }}
                    }}
                    tr {{
                        td {{ "Color Space" }}
                        td {{ "sRGB 8-bit" }}
                        td {{ "Linear 32-bit" }}
                    }}
                    tr {{
                        td {{ "Resolution" }}
                        td {{ "1280px" }}
                        td {{ "4K Full Res" }}
                    }}
                }}
            }}
        }}
    }}
}}
"##
            ),
        },
        ZenStarterTemplate {
            id: "vr180_stereoscopic_cinema",
            name: "🕶 8. Stereoscopic VR180 & Deep-Field Cinema Stage",
            subtitle: "Design Technique: Immersive `mode: vr180` stereoscopic panoramic exhibition combined with a widescreen 1080p video stage and multi-stem audio deck.",
            sml: format!(
                r##"space "Solstice VR180 & Widescreen Cinema Pavilion" (version: "0.9.0", author: "Edit Me", hide_title_banner: true) {{
    @theme {{
        mode: dark
        background: #05070e
        surface: rgba(12, 17, 30, 0.90)
        text_primary: #f8fafc
        text_muted: #94a3b8
        accent: #a855f7
        border: rgba(168, 85, 247, 0.35)
        font_heading:avenir
        font_body: system-ui
        font_mono: consolas
    }}

    navbar "SOLSTICE PAVILION // VR180 & CINEMA" (href: "#top") {{
        nav_link "Cinema Stage" (href: "#top")
        nav_link "VR180 Plates" (href: "#top")
        nav_link "SpacePages" (href: "space://spacelist.space")
    }}

    grid (columns: 12, gap: 18px) {{
        video "1080p Deep-Field Cinema Stage" (span: 8, src: "media/galaxy_rotating_1080p.mp4", poster: "media/Cosmic_Motion_Studio_banner_plan…_707b5b4c.jpg", autoplay: true, loop: true, muted: true, controls: true, height: 340px) {{
            caption: "Hardware-accelerated widescreen cinema stream paired with spatial audio stems."
        }}

        deck "Spatial Soundscape & Commentary Stems" (span: 4, padding: 20px) {{
            track "01. Solstice Horizon Drone (48kHz PCM)" (src: "media/galaxy_soundscape.wav", duration: "03:42")
            track "02. Curatorial Exhibition Walkthrough" (src: "media/autumn_approach.wav", duration: "04:15")
            "Combine an inline 8-column cinema player with a 4-column multi-track audio deck for film, game, and album showcases."
        }}

        gallery "Stereoscopic VR180 Equirectangular Plates" (span: 12, mode: "vr180", columns: 2, padding: 20px) {{
            item "Solstice Pavilion — Left/Right Stereoscopic Horizon" (src: "media/high-res-coastal-study.jpeg", caption: "VR180 projection mode frames wide-field panoramic plates for immersive spatial inspection.", full_resolution: true)
            item "Orbital Perihelion — Dual-Star Telemetry Plate" (src: "media/comet-2-suns.jpeg", caption: "High-contrast astronomical plate rendered with zero DOM compression.", full_resolution: true)
        }}
    }}
}}
"##
            ),
        },
        ZenStarterTemplate {
            id: "glass_bento_telemetry_dashboard",
            name: "🎛 9. Glassmorphism Bento Dashboard & Live SQLite Telemetry",
            subtitle: "Design Technique: Translucent multi-span Bento box architecture (3/6/3 & 5/7) with live `@state` controls, progress meters, and embedded SQLite database table.",
            sml: format!(
                r##"space "Translucent Bento Dashboard & Live Telemetry" (version: "0.9.0", author: "Edit Me", hide_title_banner: true) {{
    @theme {{
        mode: dark
        background: #070b14
        surface: rgba(15, 23, 42, 0.78)
        text_primary: #f1f5f9
        text_muted: #94a3b8
        accent: #22d3ee
        border: rgba(34, 211, 238, 0.30)
        font_heading: helvetica
        font_body: system-ui
        font_mono: consolas
    }}

    @state {{
        studio_name: "Saxon Spatial Lab"
        gain_level: "84"
        active_bus: "Master Spatial Bus"
    }}

    navbar "SAXON SPATIAL LAB // BENTO TELEMETRY" (href: "#top") {{
        nav_link "Control Deck" (href: "#top")
        nav_link "SQL Catalog" (href: "#top")
        nav_link "SpacePages" (href: "space://spacelist.space")
    }}

    grid (columns: 12, gap: 16px) {{
        card "Bento Tile 01 — Identity" (span: 3, padding: 18px) {{
            headline: "Modular Bento Grid"
            status: "Span 3/12 Tile"
            "Bento layouts group complex metrics into scannable, rounded translucent cards."
            sticker "Studio Seal" (src: "{lotus}", width: 76px, height: 76px, align: "center")
        }}

        panel "Bento Tile 02 — Reactive @state Control Deck" (span: 6, padding: 20px) {{
            headline: "Zero-JavaScript Two-Way State Binding"
            status: "Mutate @state live — every output updates on the same frame"
            input "Studio Callsign" (bind: "studio_name")
            input "Output Gain %" (type: "range", bind: "gain_level", min: 0, max: 100, step: 1)
            output (label: "Active Studio", name: "studio_name")
            output (label: "Bus Output %", name: "gain_level")
            progress (value: 84, max: 100)
        }}

        card "Bento Tile 03 — Signal Health" (span: 3, padding: 18px, align: center) {{
            headline: "Live Bus Meter"
            status: "Span 3/12 Tile"
            meter (value: 0.88, min: 0.0, max: 1.0, low: 0.25, high: 0.75)
            gif "Telemetry Pulse" (src: "{orb_gif}", width: 72px, height: 72px, align: "center")
        }}

        card "Bento Tile 04 — Visual Plate" (span: 5, padding: 18px) {{
            headline: "Hardware Synthesis Archive"
            image "Frozen World Plate" (src: "media/frozen-world.jpeg", radius: 10px)
            "Pair visual photography tiles right alongside live database tables."
        }}

        panel "Bento Tile 05 — Declarative SQLite Catalog" (span: 7, padding: 18px) {{
            headline: "Native SQL Query Without Backend Glue"
            status: "Rendered directly by the SML sql_table tag"
            sql_table "Studio Hardware & DSP Inventory" (driver: "sqlite", db: "space_studio_demo.sqlite", query: "SELECT id, name, category, price FROM studio_catalog ORDER BY id LIMIT 5;")
        }}
    }}
}}
"##
            ),
        },
        ZenStarterTemplate {
            id: "tactile_broadside_manuscript",
            name: "✒ 10. Tactile Broadside Press & Lyric Manuscript Folio",
            subtitle: "Design Technique: Warm archival broadside print surface with classical Palatino/Georgia typography, multi-column poetry folios, wax-seal cutouts & collapsible notes.",
            sml: r##"space "Northern Broadside Press & Lyric Study" (version: "0.9.0", author: "Edit Me", hide_title_banner: true) {
    @theme {
        mode: light
        background: #efe8d8
        surface: rgba(251, 247, 238, 0.96)
        text_primary: #1c1917
        text_muted: #57534e
        accent: #9a3412
        border: rgba(154, 52, 18, 0.28)
        font_heading: palatino
        font_body: georgia
        font_mono: courier
    }

    navbar "NORTHERN BROADSIDE PRESS // FOLIO NO. IV" (href: "#top") {
        nav_link "Manuscript" (href: "#top")
        nav_link "Conservatory" (href: "space://conservatory.space")
        nav_link "SpacePages" (href: "space://spacelist.space")
    }

    card "FOLIO BROADSIDE NO. IV — AUTUMN LIBRETTO" (span: 12, lock_middle: true, position: "center", max_width: 920px, padding: 28px) {
        banner "" (src: "media/Woman_writing_lyrics_on_paper_af3b4e70.jpg", radius: 10px, dim: 0.0, full_resolution: true) {}

        grid (columns: 12, gap: 11px) {
            card "I. First Movement — The Handwritten Score" (span: 6, padding: 22px, border_left_width: 4px, border_left_color: "#9a3412", snap_vertical: true) {
                headline: "Classical Book Typography"
                status: "Palatino Headings • Georgia Body"
                "Long before glowing screens, broadside presses paired engraved woodcuts with generous margins and warm cotton paper."
                "Click directly on this paragraph or heading on the SpaceIDE visual canvas to compose your own poetry, lyrics, or essay in place."
                blockquote (cite: "Folio Press — Manuscript Note") {
                    "When typography breathes on warm parchment, the reader slows down to savour every line."
                }
            }

            card "II. Second Movement — Illuminated Plates" (span: 6, padding: 22px, snap_vertical: true) {
                headline: "Tactile Paper & Ink"
                status: "Archival Plate Pairing"
                image "Handwritten Space Code on Paper" (src: "media/space-code-on-paper.jpeg", radius: 8px, full_resolution: true)
                details "Read Printer's Colophon & Archival Notes (Click to Expand)" {
                    "Set in Palatino and Georgia on warm #efe8d8 broadside stock. Use SpaceBrowser's built-in Native Print Studio (⌘P) to print this broadside directly to paper."
                }
            }
        }
    }
}
"##
            .to_string(),
        },
        ZenStarterTemplate {
            id: "sqlite_cms_bulletin_editor",
            name: "📰 11. Live Bulletin CMS (SQLite Editor → Second Page)",
            subtitle: "Active SQLite CMS: Edit headline, copy & publish dispatches into `zen_cms_demo.sqlite` — opens a live second `.space` reader page that displays your edits.",
            sml: format!(
                r##"space "Kyoto Bulletin — SQLite CMS Editor" (version: "0.9.0", author: "Edit Me", hide_title_banner: true) {{
    @theme {{
        mode: dark
        background: #09131f
        surface: rgba(15, 29, 46, 0.90)
        text_primary: #e0f2fe
        text_muted: #93c5fd
        accent: #38bdf8
        border: rgba(56, 189, 248, 0.34)
        font_heading: helvetica
        font_body: system-ui
        font_mono: consolas
    }}

    @state {{
        page_title: "Kyoto Spatial Bulletin"
        page_subtitle: "Live Community Dispatches"
        page_body: "Updated live from SpaceBrowser's declarative SQLite CMS Editor!"
        page_status: "Live"
        entry_author: "Editorial Desk"
        entry_headline: "Breaking Spatial Update"
        entry_message: "This entry was written straight to zen_cms_demo.sqlite and appears on the second page."
    }}

    navbar "BULLETIN CMS EDITOR // SQLITE → LIVE PAGE" (href: "#editor", full_width: true) {{
        nav_link "Open Live Bulletin Page →" (href: "{bulletin_live}")
        nav_link "SpacePages" (href: "space://spacelist.space")
    }}

    grid (columns: 12, gap: 18px) {{
        panel "1. Edit Second Page Header & Body (SQLite UPDATE)" (span: 6, id: "editor", padding: 20px) {{
            headline: "Live Page Content Editor"
            status: "Writes directly to zen_pages (slug = 'bulletin') in zen_cms_demo.sqlite"
            input "Second Page Title" (bind: "page_title")
            input "Subtitle" (bind: "page_subtitle")
            input "Main Body Copy" (bind: "page_body")
            input "Status Badge" (bind: "page_status")
            row (gap: 10px) {{
                button "💾 Save to Second Page (SQLite)" (db: "zen_cms_demo.sqlite", sql: "UPDATE zen_pages SET title = '{{{{page_title}}}}', subtitle = '{{{{page_subtitle}}}}', body = '{{{{page_body}}}}', status = '{{{{page_status}}}}', updated_at = datetime('now') WHERE slug = 'bulletin';", background: "#0284c7", color: "#ffffff")
                button "🌐 View Live Second Page →" (href: "{bulletin_live}", background: "#16a34a", color: "#ffffff")
            }}
        }}

        panel "2. Post New Dispatch to Second Page (SQLite INSERT)" (span: 6, padding: 20px) {{
            headline: "Append New Live Entry"
            status: "Inserts a new row into zen_entries for the second page"
            input "Author" (bind: "entry_author")
            input "Dispatch Headline" (bind: "entry_headline")
            input "Message" (bind: "entry_message")
            button "➕ Publish Dispatch to SQLite" (db: "zen_cms_demo.sqlite", sql: "INSERT INTO zen_entries (page_slug, author, headline, message, category) VALUES ('bulletin', '{{{{entry_author}}}}', '{{{{entry_headline}}}}', '{{{{entry_message}}}}', 'Dispatch');", background: "#7c3aed", color: "#ffffff")
        }}

        panel "3. Live SQLite Preview (Shared with Second Page)" (span: 12, padding: 18px) {{
            sql_table "zen_pages (bulletin)" (driver: "sqlite", db: "zen_cms_demo.sqlite", query: "SELECT title, subtitle, body, status, updated_at FROM zen_pages WHERE slug = 'bulletin';")
            sql_table "zen_entries (bulletin)" (driver: "sqlite", db: "zen_cms_demo.sqlite", query: "SELECT id, author, headline, message, created_at FROM zen_entries WHERE page_slug = 'bulletin' ORDER BY id DESC LIMIT 6;")
        }}
    }}
}}
"##,
                bulletin_live = assets.bulletin_live_space,
            ),
        },
        ZenStarterTemplate {
            id: "sqlite_cms_gallery_curator",
            name: "🖼 12. Exhibition Curator CMS (SQLite → Live Gallery Page)",
            subtitle: "Active SQLite Curator: Update exhibition notes and add new artwork plates to `zen_cms_demo.sqlite`, updating the companion Live Exhibition `.space` page.",
            sml: format!(
                r##"space "Autumn Light — SQLite Exhibition Curator" (version: "0.9.0", author: "Edit Me", hide_title_banner: true) {{
    @theme {{
        mode: dark
        background: #120f0c
        surface: rgba(28, 23, 18, 0.92)
        text_primary: #fef3c7
        text_muted: #d6d3d1
        accent: #d4af37
        border: rgba(212, 175, 55, 0.34)
        font_heading: palatino
        font_body: georgia
        font_mono: consolas
    }}

    @state {{
        exhibit_title: "Autumn Light Exhibition"
        exhibit_subtitle: "Curated Spatial Photography"
        exhibit_notes: "Featuring coastal horizons, nocturnal studies, and archival large-format plates."
        exhibit_status: "Open"
        plate_artist: "E. Vance"
        plate_title: "Plate 02 — Midnight Tide"
        plate_notes: "Long-exposure study printed on warm baryta cotton rag."
    }}

    navbar "EXHIBITION CURATOR // SQLITE → LIVE GALLERY" (href: "#curator", full_width: true) {{
        nav_link "Open Live Exhibition Page →" (href: "{gallery_live}")
        nav_link "SpacePages" (href: "space://spacelist.space")
    }}

    grid (columns: 12, gap: 18px) {{
        panel "1. Update Exhibition Overview (SQLite UPDATE)" (span: 6, id: "curator", padding: 20px) {{
            headline: "Curatorial Wall Text"
            input "Exhibition Title" (bind: "exhibit_title")
            input "Subtitle" (bind: "exhibit_subtitle")
            input "Curator's Statement" (bind: "exhibit_notes")
            input "Gallery Status" (bind: "exhibit_status")
            row (gap: 10px) {{
                button "💾 Update Live Exhibition" (db: "zen_cms_demo.sqlite", sql: "UPDATE zen_pages SET title = '{{{{exhibit_title}}}}', subtitle = '{{{{exhibit_subtitle}}}}', body = '{{{{exhibit_notes}}}}', status = '{{{{exhibit_status}}}}', updated_at = datetime('now') WHERE slug = 'gallery_exhibit';", background: "#b45309", color: "#ffffff")
                button "🖼 Open Live Gallery Page →" (href: "{gallery_live}", background: "#15803d", color: "#ffffff")
            }}
        }}

        panel "2. Catalogue New Artwork Plate (SQLite INSERT)" (span: 6, padding: 20px) {{
            headline: "Add Plate to Exhibition"
            input "Artist / Photographer" (bind: "plate_artist")
            input "Artwork Title" (bind: "plate_title")
            input "Catalogue Notes" (bind: "plate_notes")
            button "➕ Add Plate to SQLite Catalogue" (db: "zen_cms_demo.sqlite", sql: "INSERT INTO zen_entries (page_slug, author, headline, message, category) VALUES ('gallery_exhibit', '{{{{plate_artist}}}}', '{{{{plate_title}}}}', '{{{{plate_notes}}}}', 'Plate');", background: "#9a3412", color: "#ffffff")
        }}

        panel "3. Live Exhibition SQLite State" (span: 12, padding: 18px) {{
            sql_table "Exhibition Header (gallery_exhibit)" (driver: "sqlite", db: "zen_cms_demo.sqlite", query: "SELECT title, subtitle, body, status, updated_at FROM zen_pages WHERE slug = 'gallery_exhibit';")
            sql_table "Catalogue Plates" (driver: "sqlite", db: "zen_cms_demo.sqlite", query: "SELECT id, author, headline, message, created_at FROM zen_entries WHERE page_slug = 'gallery_exhibit' ORDER BY id DESC LIMIT 6;")
        }}
    }}
}}
"##,
                gallery_live = assets.gallery_live_space,
            ),
        },
        ZenStarterTemplate {
            id: "sqlite_cms_cafe_menu_editor",
            name: "☕ 13. Café Specials CMS (SQLite Menu → Live Menu Page)",
            subtitle: "Active SQLite Menu Board: Update daily café announcements and add seasonal drinks/pastries into `zen_cms_demo.sqlite` to edit the Live Menu `.space` page.",
            sml: format!(
                r##"space "Roastery & Tea Bar — SQLite Menu Editor" (version: "0.9.0", author: "Edit Me", hide_title_banner: true) {{
    @theme {{
        mode: light
        background: #f8f4ec
        surface: #ffffff
        text_primary: #1c1917
        text_muted: #57534e
        accent: #b45309
        border: rgba(180, 83, 9, 0.25)
        font_heading: georgia
        font_body: system-ui
        font_mono: consolas
    }}

    @state {{
        cafe_title: "Roastery & Tea Bar"
        cafe_subtitle: "Today's Freshly Brewed Specials"
        cafe_note: "Fresh cardamom buns out of the oven at 9am. Oat & almond milk available."
        cafe_status: "Serving"
        barista_name: "Counter Team"
        item_name: "Cardamom Espresso Tonic — $5.25"
        item_desc: "Double Ethiopian espresso poured over chilled botanical tonic and orange peel."
    }}

    navbar "CAFÉ MENU EDITOR // SQLITE → LIVE MENU BOARD" (href: "#menu_ed", full_width: true) {{
        nav_link "Open Live Menu Page →" (href: "{menu_live}")
        nav_link "SpacePages" (href: "space://spacelist.space")
    }}

    grid (columns: 12, gap: 18px) {{
        panel "1. Edit Counter Announcement (SQLite UPDATE)" (span: 6, id: "menu_ed", padding: 20px) {{
            headline: "Menu Board Header"
            input "Café Name" (bind: "cafe_title")
            input "Daily Tagline" (bind: "cafe_subtitle")
            input "Counter Notice" (bind: "cafe_note")
            input "Service Status" (bind: "cafe_status")
            row (gap: 10px) {{
                button "💾 Update Live Menu Board" (db: "zen_cms_demo.sqlite", sql: "UPDATE zen_pages SET title = '{{{{cafe_title}}}}', subtitle = '{{{{cafe_subtitle}}}}', body = '{{{{cafe_note}}}}', status = '{{{{cafe_status}}}}', updated_at = datetime('now') WHERE slug = 'menu_board';", background: "#b45309", color: "#ffffff")
                button "☕ Open Live Menu Page →" (href: "{menu_live}", background: "#15803d", color: "#ffffff")
            }}
        }}

        panel "2. Add Daily Special Item (SQLite INSERT)" (span: 6, padding: 20px) {{
            headline: "Post New Drink or Pastry"
            input "Prepared By" (bind: "barista_name")
            input "Item & Price" (bind: "item_name")
            input "Tasting Notes" (bind: "item_desc")
            button "➕ Add Special to Live Menu" (db: "zen_cms_demo.sqlite", sql: "INSERT INTO zen_entries (page_slug, author, headline, message, category) VALUES ('menu_board', '{{{{barista_name}}}}', '{{{{item_name}}}}', '{{{{item_desc}}}}', 'Special');", background: "#0f766e", color: "#ffffff")
        }}

        panel "3. Live Menu SQLite Preview" (span: 12, padding: 18px) {{
            sql_table "Menu Header (menu_board)" (driver: "sqlite", db: "zen_cms_demo.sqlite", query: "SELECT title, subtitle, body, status, updated_at FROM zen_pages WHERE slug = 'menu_board';")
            sql_table "Today's Specials" (driver: "sqlite", db: "zen_cms_demo.sqlite", query: "SELECT id, author, headline, message, created_at FROM zen_entries WHERE page_slug = 'menu_board' ORDER BY id DESC LIMIT 6;")
        }}
    }}
}}
"##,
                menu_live = assets.menu_live_space,
            ),
        },
        ZenStarterTemplate {
            id: "sqlite_cms_mission_changelog",
            name: "🚀 14. Mission Changelog CMS (SQLite → Live Status Page)",
            subtitle: "Active SQLite Ops Console: Update live mission status and append release notes to `zen_cms_demo.sqlite`, syncing directly to the Live Status `.space` page.",
            sml: format!(
                r##"space "Starship OS — SQLite Ops Console" (version: "0.9.0", author: "Edit Me", hide_title_banner: true) {{
    @theme {{
        mode: dark
        background: #060d12
        surface: rgba(11, 22, 30, 0.92)
        text_primary: #ecfdf5
        text_muted: #94a3b8
        accent: #22c55e
        border: rgba(34, 197, 94, 0.32)
        font_heading: helvetica
        font_body: system-ui
        font_mono: consolas
    }}

    @state {{
        ops_title: "Starship OS — Mission Log"
        ops_subtitle: "Live Engineering Telemetry"
        ops_banner: "All spatial render pipelines and SQLite bridges operating at 100% nominal."
        ops_status: "Nominal"
        eng_author: "Flight Ops"
        rel_version: "v0.9.6 — Shared .sml Stylesheets"
        rel_notes: "Deployed site-wide .sml stylesheet merging and edge-to-edge full-width navbars."
    }}

    navbar "OPS CONSOLE // SQLITE → LIVE STATUS PAGE" (href: "#ops", full_width: true) {{
        nav_link "Open Live Status Page →" (href: "{releases_live}")
        nav_link "SpacePages" (href: "space://spacelist.space")
    }}

    grid (columns: 12, gap: 18px) {{
        panel "1. Update Public Status Banner (SQLite UPDATE)" (span: 6, id: "ops", padding: 20px) {{
            headline: "Mission Status Control"
            input "System Title" (bind: "ops_title")
            input "Subtitle" (bind: "ops_subtitle")
            input "Status Message" (bind: "ops_banner")
            input "Health State" (bind: "ops_status")
            row (gap: 10px) {{
                button "💾 Publish Status to SQLite" (db: "zen_cms_demo.sqlite", sql: "UPDATE zen_pages SET title = '{{{{ops_title}}}}', subtitle = '{{{{ops_subtitle}}}}', body = '{{{{ops_banner}}}}', status = '{{{{ops_status}}}}', updated_at = datetime('now') WHERE slug = 'release_notes';", background: "#16a34a", color: "#ffffff")
                button "🚀 Open Live Status Page →" (href: "{releases_live}", background: "#0284c7", color: "#ffffff")
            }}
        }}

        panel "2. Log New Release Note (SQLite INSERT)" (span: 6, padding: 20px) {{
            headline: "Append Changelog Entry"
            input "Engineer / Team" (bind: "eng_author")
            input "Release Headline" (bind: "rel_version")
            input "Summary" (bind: "rel_notes")
            button "➕ Push Release Note to SQLite" (db: "zen_cms_demo.sqlite", sql: "INSERT INTO zen_entries (page_slug, author, headline, message, category) VALUES ('release_notes', '{{{{eng_author}}}}', '{{{{rel_version}}}}', '{{{{rel_notes}}}}', 'Release');", background: "#7c3aed", color: "#ffffff")
        }}

        panel "3. Live Telemetry SQLite Preview" (span: 12, padding: 18px) {{
            sql_table "Status Banner (release_notes)" (driver: "sqlite", db: "zen_cms_demo.sqlite", query: "SELECT title, subtitle, body, status, updated_at FROM zen_pages WHERE slug = 'release_notes';")
            sql_table "Recent Releases" (driver: "sqlite", db: "zen_cms_demo.sqlite", query: "SELECT id, author, headline, message, created_at FROM zen_entries WHERE page_slug = 'release_notes' ORDER BY id DESC LIMIT 6;")
        }}
    }}
}}
"##,
                releases_live = assets.releases_live_space,
            ),
        },
        ZenStarterTemplate {
            id: "studio_console_scm",
            name: "🎛 15. Studio Console & .scm Showcase (Original)",
            subtitle: "100% original zero-JS music-plugin console template — brushed-metal Dark Space navbar, 7 hardware colour themes, backlit LED switches, neon heading shadows & Vanilla Colorful picker.",
            sml: include_str!("../media/zen_studio_console.space").to_string(),
        },
    ]
}

#[derive(Debug, Clone)]
pub enum ZenStudioAction {
    None,
    LoadTemplateSml { name: String, sml: String },
    InsertNode(SmlNode),
}

pub struct ZenPictureStudioState {
    pub open: bool,
    pub active_tab: usize,

    // Banner / Sticker builder fields
    pub banner_title: String,
    pub banner_subtitle: String,
    pub banner_src: String,
    pub banner_slides_csv: String,
    pub banner_interval_secs: f32,
    pub banner_overlay_src: String,
    pub banner_height: f32,
    pub banner_full_res: bool,

    pub sticker_title: String,
    pub sticker_src: String,
    pub sticker_width: f32,

    // Pictorial Rollover Button builder fields
    pub roll_label: String,
    pub roll_src: String,
    pub roll_hover_src: String,
    pub roll_active_src: String,
    pub roll_href: String,
    pub roll_width: f32,
    pub roll_height: f32,
    pub roll_radius: f32,

    // GIF & Inline Video builder fields
    pub gif_title: String,
    pub gif_src: String,
    pub gif_width: f32,

    pub video_title: String,
    pub video_src: String,
    pub video_poster: String,
    pub video_height: f32,
    pub video_autoplay: bool,
    pub video_loop: bool,
    pub video_muted: bool,
}

impl Default for ZenPictureStudioState {
    fn default() -> Self {
        let assets = ensure_zen_demo_assets();
        Self {
            open: false,
            active_tab: 0,
            banner_title: "Visual Horizon Banner".to_string(),
            banner_subtitle: "Layered JPEG/PNG photography with optional transparent PNG overlay"
                .to_string(),
            banner_src: "media/Space.jpeg".to_string(),
            banner_slides_csv: "media/Space.jpeg, media/comet-2-suns.jpeg, media/frozen-world.jpeg".to_string(),
            banner_interval_secs: 4.0,
            banner_overlay_src: assets.wave_overlay_png.clone(),
            banner_height: 240.0,
            banner_full_res: true,

            sticker_title: "Transparent PNG Cutout".to_string(),
            sticker_src: assets.lotus_png.clone(),
            sticker_width: 120.0,

            roll_label: "Explore Gallery".to_string(),
            roll_src: assets.rollover_idle_png.clone(),
            roll_hover_src: assets.rollover_hover_png.clone(),
            roll_active_src: assets.rollover_active_png.clone(),
            roll_href: "#gallery".to_string(),
            roll_width: 220.0,
            roll_height: 60.0,
            roll_radius: 12.0,

            gif_title: "Fun Animated GIF".to_string(),
            gif_src: assets.sparkle_gif.clone(),
            gif_width: 96.0,

            video_title: "Inline Atmospheric Video".to_string(),
            video_src: "media/galaxy_rotating_1080p.mp4".to_string(),
            video_poster: "media/Space.jpeg".to_string(),
            video_height: 320.0,
            video_autoplay: true,
            video_loop: true,
            video_muted: true,
        }
    }
}

impl ZenPictureStudioState {
    pub fn render_window(&mut self, ctx: &egui::Context) -> ZenStudioAction {
        if !self.open {
            return ZenStudioAction::None;
        }
        let mut keep_open = self.open;
        let mut out_action = ZenStudioAction::None;

        egui::Window::new("🎨 Zen Picture Studio — Visual Web Design & Starter Templates")
            .open(&mut keep_open)
            .resizable(true)
            .default_width(680.0)
            .default_height(540.0)
            .show(ctx, |ui| {
                ui.label(
                    RichText::new(
                        "Design rich pictorial websites inspired by CSS Zen Garden — combine JPEG/PNG banners, transparent PNG stickers, animated GIFs, pictorial rollover buttons & inline MP4 video!",
                    )
                    .size(12.0)
                    .color(Color32::from_rgb(148, 163, 184)),
                );
                ui.add_space(6.0);

                ui.horizontal_wrapped(|ui| {
                    for (idx, lbl) in [
                        "🏛 1. CSS Zen Garden Starter Templates",
                        "🖼 2. Banners & Transparent PNGs",
                        "🔘 3. Pictorial Rollover Buttons",
                        "🎞 4. Fun GIFs & Inline Video",
                    ]
                    .iter()
                    .enumerate()
                    {
                        if ui.selectable_label(self.active_tab == idx, *lbl).clicked() {
                            self.active_tab = idx;
                        }
                    }
                });
                ui.separator();

                egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                    match self.active_tab {
                        0 => {
                            ui.label(
                                RichText::new(
                                    "Pick any beginner-friendly visual template below to load it onto the canvas — then swap pictures, colours, and text to make it your own:",
                                )
                                .color(Color32::from_rgb(125, 211, 252)),
                            );
                            ui.add_space(6.0);
                            for tpl in build_zen_starter_templates() {
                                ui.group(|ui| {
                                    ui.set_min_width(ui.available_width() - 8.0);
                                    ui.horizontal_wrapped(|ui| {
                                        ui.label(
                                            RichText::new(tpl.name)
                                                .size(14.0)
                                                .strong()
                                                .color(Color32::from_rgb(250, 204, 21)),
                                        );
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                if ui
                                                    .button(
                                                        RichText::new("✨ Load Template")
                                                            .strong()
                                                            .color(Color32::from_rgb(56, 189, 248)),
                                                    )
                                                    .clicked()
                                                {
                                                    out_action = ZenStudioAction::LoadTemplateSml {
                                                        name: tpl.name.to_string(),
                                                        sml: tpl.sml.clone(),
                                                    };
                                                }
                                            },
                                        );
                                    });
                                    ui.label(
                                        RichText::new(tpl.subtitle)
                                            .size(12.0)
                                            .color(Color32::from_rgb(203, 213, 225)),
                                    );
                                });
                                ui.add_space(6.0);
                            }
                        }
                        1 => {
                            ui.heading("🖼 Insert Layered Graphic Banner (JPEG / PNG + Transparent Overlay)");
                            egui::Grid::new("zen_banner_grid")
                                .num_columns(2)
                                .spacing([12.0, 6.0])
                                .show(ui, |ui| {
                                    ui.label("Banner Title:");
                                    ui.text_edit_singleline(&mut self.banner_title);
                                    ui.end_row();

                                    ui.label("Subtitle:");
                                    ui.text_edit_singleline(&mut self.banner_subtitle);
                                    ui.end_row();

                                    ui.label("Backdrop Picture (.jpg/.png):");
                                    ui.text_edit_singleline(&mut self.banner_src);
                                    ui.end_row();

                                    ui.label("Multi-Image Slideshow (`images`):");
                                    ui.text_edit_singleline(&mut self.banner_slides_csv);
                                    ui.end_row();

                                    ui.label("Slide Advance Time (`interval`):");
                                    ui.add(
                                        egui::Slider::new(&mut self.banner_interval_secs, 1.0..=30.0)
                                            .suffix("s"),
                                    );
                                    ui.end_row();

                                    ui.label("Transparent PNG Overlay (optional):");
                                    ui.text_edit_singleline(&mut self.banner_overlay_src);
                                    ui.end_row();

                                    ui.label("Banner Height (px):");
                                    ui.add(egui::Slider::new(&mut self.banner_height, 120.0..=520.0));
                                    ui.end_row();

                                    ui.label("Resolution:");
                                    ui.checkbox(
                                        &mut self.banner_full_res,
                                        "🖼 Use Full Resolution Picture (up to 4K)",
                                    );
                                    ui.end_row();
                                });
                            ui.add_space(6.0);
                            ui.horizontal_wrapped(|ui| {
                                if ui
                                    .button(RichText::new("➕ Insert Single-Image Banner").strong())
                                    .clicked()
                                {
                                    let mut n = SmlNode {
                                        kind: "banner".to_string(),
                                        title: Some(self.banner_title.clone()),
                                        ..Default::default()
                                    };
                                    n.set_prop_quoted("src", &self.banner_src);
                                    if !self.banner_overlay_src.trim().is_empty() {
                                        n.set_prop_quoted("overlay_src", self.banner_overlay_src.trim());
                                    }
                                    if !self.banner_subtitle.trim().is_empty() {
                                        n.set_prop_quoted("subtitle", self.banner_subtitle.trim());
                                    }
                                    n.set_prop_clean("height", &format!("{:.0}px", self.banner_height));
                                    n.set_prop_clean("radius", "14px");
                                    n.set_prop_clean("dim", "0.26");
                                    if self.banner_full_res {
                                        n.set_prop_clean("full_resolution", "true");
                                    }
                                    out_action = ZenStudioAction::InsertNode(n);
                                }
                                if ui
                                    .button(
                                        RichText::new("🎞 Insert Multi-Image Slideshow Banner")
                                            .color(Color32::from_rgb(56, 189, 248))
                                            .strong(),
                                    )
                                    .clicked()
                                {
                                    let mut n = SmlNode {
                                        kind: "banner".to_string(),
                                        title: Some(self.banner_title.clone()),
                                        ..Default::default()
                                    };
                                    n.set_prop_quoted("src", &self.banner_src);
                                    if !self.banner_slides_csv.trim().is_empty() {
                                        n.set_prop_quoted("images", self.banner_slides_csv.trim());
                                    }
                                    n.set_prop_clean(
                                        "interval",
                                        &format!("{:.1}s", self.banner_interval_secs),
                                    );
                                    if !self.banner_overlay_src.trim().is_empty() {
                                        n.set_prop_quoted("overlay_src", self.banner_overlay_src.trim());
                                    }
                                    if !self.banner_subtitle.trim().is_empty() {
                                        n.set_prop_quoted("subtitle", self.banner_subtitle.trim());
                                    }
                                    n.set_prop_clean("height", &format!("{:.0}px", self.banner_height));
                                    n.set_prop_clean("radius", "14px");
                                    n.set_prop_clean("dim", "0.26");
                                    if self.banner_full_res {
                                        n.set_prop_clean("full_resolution", "true");
                                    }
                                    out_action = ZenStudioAction::InsertNode(n);
                                }
                            });

                            ui.separator();
                            ui.heading("✨ Insert Transparent PNG Sticker / Cutout (Zero Card Frame)");
                            egui::Grid::new("zen_sticker_grid")
                                .num_columns(2)
                                .spacing([12.0, 6.0])
                                .show(ui, |ui| {
                                    ui.label("Alt / Label:");
                                    ui.text_edit_singleline(&mut self.sticker_title);
                                    ui.end_row();

                                    ui.label("Transparent .PNG Path/URL:");
                                    ui.text_edit_singleline(&mut self.sticker_src);
                                    ui.end_row();

                                    ui.label("Sticker Width (px):");
                                    ui.add(egui::Slider::new(&mut self.sticker_width, 32.0..=480.0));
                                    ui.end_row();
                                });
                            ui.add_space(6.0);
                            if ui
                                .button(RichText::new("➕ Insert Transparent PNG Sticker").strong())
                                .clicked()
                            {
                                let mut n = SmlNode {
                                    kind: "sticker".to_string(),
                                    title: Some(self.sticker_title.clone()),
                                    ..Default::default()
                                };
                                n.set_prop_quoted("src", &self.sticker_src);
                                n.set_prop_clean("width", &format!("{:.0}px", self.sticker_width));
                                n.set_prop_quoted("align", "center");
                                out_action = ZenStudioAction::InsertNode(n);
                            }
                        }
                        2 => {
                            ui.heading("🔘 Insert Pictorial Rollover Button (Swaps Image on Mouse Hover & Click)");
                            egui::Grid::new("zen_rollover_grid")
                                .num_columns(2)
                                .spacing([12.0, 6.0])
                                .show(ui, |ui| {
                                    ui.label("Button Text Overlay (optional):");
                                    ui.text_edit_singleline(&mut self.roll_label);
                                    ui.end_row();

                                    ui.label("Normal Picture (`src`):");
                                    ui.text_edit_singleline(&mut self.roll_src);
                                    ui.end_row();

                                    ui.label("Hover Rollover Picture (`hover_src`):");
                                    ui.text_edit_singleline(&mut self.roll_hover_src);
                                    ui.end_row();

                                    ui.label("Pressed Picture (`active_src`):");
                                    ui.text_edit_singleline(&mut self.roll_active_src);
                                    ui.end_row();

                                    ui.label("Target Link / Anchor (`href`):");
                                    ui.text_edit_singleline(&mut self.roll_href);
                                    ui.end_row();

                                    ui.label("Dimensions (W × H):");
                                    ui.horizontal(|ui| {
                                        ui.add(
                                            egui::DragValue::new(&mut self.roll_width)
                                                .range(48.0..=640.0)
                                                .suffix("px"),
                                        );
                                        ui.label("×");
                                        ui.add(
                                            egui::DragValue::new(&mut self.roll_height)
                                                .range(28.0..=320.0)
                                                .suffix("px"),
                                        );
                                        ui.label("Radius:");
                                        ui.add(
                                            egui::DragValue::new(&mut self.roll_radius)
                                                .range(0.0..=48.0)
                                                .suffix("px"),
                                        );
                                    });
                                    ui.end_row();
                                });
                            ui.add_space(8.0);
                            if ui
                                .button(RichText::new("➕ Insert Pictorial Rollover Button").strong())
                                .clicked()
                            {
                                let mut n = SmlNode {
                                    kind: "rollover_button".to_string(),
                                    title: if self.roll_label.trim().is_empty() {
                                        None
                                    } else {
                                        Some(self.roll_label.trim().to_string())
                                    },
                                    ..Default::default()
                                };
                                n.set_prop_quoted("src", &self.roll_src);
                                n.set_prop_quoted("hover_src", &self.roll_hover_src);
                                if !self.roll_active_src.trim().is_empty() {
                                    n.set_prop_quoted("active_src", self.roll_active_src.trim());
                                }
                                if !self.roll_href.trim().is_empty() {
                                    n.set_prop_quoted("href", self.roll_href.trim());
                                }
                                n.set_prop_clean("width", &format!("{:.0}px", self.roll_width));
                                n.set_prop_clean("height", &format!("{:.0}px", self.roll_height));
                                n.set_prop_clean("radius", &format!("{:.0}px", self.roll_radius));
                                n.set_prop_quoted("color", "#ffffff");
                                out_action = ZenStudioAction::InsertNode(n);
                            }
                        }
                        _ => {
                            ui.heading("🎞 Insert Fun Animated GIF (Multi-Frame Looping Playback)");
                            egui::Grid::new("zen_gif_grid")
                                .num_columns(2)
                                .spacing([12.0, 6.0])
                                .show(ui, |ui| {
                                    ui.label("GIF Label / Alt:");
                                    ui.text_edit_singleline(&mut self.gif_title);
                                    ui.end_row();

                                    ui.label("Animated .GIF Path or URL:");
                                    ui.text_edit_singleline(&mut self.gif_src);
                                    ui.end_row();

                                    ui.label("Display Width (px):");
                                    ui.add(egui::Slider::new(&mut self.gif_width, 32.0..=520.0));
                                    ui.end_row();
                                });
                            ui.add_space(6.0);
                            if ui
                                .button(RichText::new("➕ Insert Animated GIF").strong())
                                .clicked()
                            {
                                let mut n = SmlNode {
                                    kind: "gif".to_string(),
                                    title: Some(self.gif_title.clone()),
                                    ..Default::default()
                                };
                                n.set_prop_quoted("src", &self.gif_src);
                                n.set_prop_clean("width", &format!("{:.0}px", self.gif_width));
                                n.set_prop_quoted("align", "center");
                                out_action = ZenStudioAction::InsertNode(n);
                            }

                            ui.separator();
                            ui.heading("🎬 Insert Inline Atmospheric Video (.mp4 / .mov / .webm)");
                            egui::Grid::new("zen_video_grid")
                                .num_columns(2)
                                .spacing([12.0, 6.0])
                                .show(ui, |ui| {
                                    ui.label("Video Title:");
                                    ui.text_edit_singleline(&mut self.video_title);
                                    ui.end_row();

                                    ui.label("Video File / URL (`src`):");
                                    ui.text_edit_singleline(&mut self.video_src);
                                    ui.end_row();

                                    ui.label("Poster Still Picture (`poster`):");
                                    ui.text_edit_singleline(&mut self.video_poster);
                                    ui.end_row();

                                    ui.label("Player Height (px):");
                                    ui.add(egui::Slider::new(&mut self.video_height, 160.0..=640.0));
                                    ui.end_row();

                                    ui.label("Playback Options:");
                                    ui.horizontal_wrapped(|ui| {
                                        ui.checkbox(&mut self.video_autoplay, "Autoplay");
                                        ui.checkbox(&mut self.video_loop, "Loop");
                                        ui.checkbox(&mut self.video_muted, "Muted");
                                    });
                                    ui.end_row();
                                });
                            ui.add_space(6.0);
                            if ui
                                .button(RichText::new("➕ Insert Inline Video").strong())
                                .clicked()
                            {
                                let mut n = SmlNode {
                                    kind: "video".to_string(),
                                    title: Some(self.video_title.clone()),
                                    ..Default::default()
                                };
                                n.set_prop_quoted("src", &self.video_src);
                                if !self.video_poster.trim().is_empty() {
                                    n.set_prop_quoted("poster", self.video_poster.trim());
                                }
                                n.set_prop_clean("height", &format!("{:.0}px", self.video_height));
                                n.set_prop_clean(
                                    "autoplay",
                                    if self.video_autoplay { "true" } else { "false" },
                                );
                                n.set_prop_clean(
                                    "loop",
                                    if self.video_loop { "true" } else { "false" },
                                );
                                n.set_prop_clean(
                                    "muted",
                                    if self.video_muted { "true" } else { "false" },
                                );
                                n.set_prop_clean("controls", "true");
                                out_action = ZenStudioAction::InsertNode(n);
                            }
                        }
                    }
                });

                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.small("Tip: After inserting or loading a template, select any element on the canvas to tweak its pictures, Full Resolution mode, or Hold Middle width!");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |_ui| {
                        let _ = Vec2::ZERO;
                    });
                });
            });

        self.open = keep_open;
        out_action
    }
}
