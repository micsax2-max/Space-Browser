//! Space Code Module (`.scm`) loader, preset resolver, and native motion math.
//!
//! `.scm` files let `.space` documents import reusable declarative behavior presets and
//! UI modules — similar to Rust's `mod` / `use` system — replacing common JavaScript
//! website libraries (Framer Motion scroll-into-view, KPI count-up, infinite marquee,
//! hover-lift, neon pulse-glow, typewriter reveal) with native 60 FPS Rust GPU execution.

use crate::parser::{SmlNode, SmlParser};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Built-in standard Framer Motion & web-behavior `.scm` module (`modules/motion.scm`).
pub const STD_MOTION_SCM: &str = r#"// Space Code Module: motion.scm (Framer Motion & Modern Web Behaviors — Zero JS)
module "motion" (version: "1.0.0", author: "SpaceBrowser Standard Library") {
    @preset "scroll_reveal" {
        motion: "fade_up"
        duration: "560ms"
        delay: "0ms"
        distance: "24px"
        once: "true"
    }
    @preset "fade_in" {
        motion: "fade_in"
        duration: "520ms"
        delay: "0ms"
        once: "true"
    }
    @preset "slide_left" {
        motion: "slide_left"
        duration: "560ms"
        distance: "32px"
        once: "true"
    }
    @preset "slide_right" {
        motion: "slide_right"
        duration: "560ms"
        distance: "32px"
        once: "true"
    }
    @preset "count_up" {
        motion: "count_up"
        duration: "1200ms"
        once: "true"
    }
    @preset "marquee" {
        motion: "marquee"
        speed: "52px"
    }
    @preset "hover_lift" {
        motion: "hover_lift"
        lift: "5px"
    }
    @preset "pulse_glow" {
        motion: "pulse_glow"
        speed: "2.2s"
    }
    @preset "typewriter" {
        motion: "typewriter"
        speed: "34ms"
        once: "true"
    }
}
"#;

/// Built-in standard UI effects `.scm` module (`modules/ui_fx.scm`).
pub const STD_UI_FX_SCM: &str = r#"// Space Code Module: ui_fx.scm (Glassmorphic & Interactive UI Presets)
module "ui_fx" (version: "1.0.0", author: "SpaceBrowser Standard Library") {
    @preset "glass_card" {
        motion: "hover_lift"
        radius: "14px"
        padding: "20px"
    }
    @preset "neon_card" {
        motion: "pulse_glow"
        radius: "14px"
        padding: "20px"
    }
}
"#;

/// Built-in GSAP `.scm` module (`modules/gsap.scm`).
pub const STD_GSAP_SCM: &str = r#"// Space Code Module: gsap.scm (GSAP ScrollTrigger, Easings, Parallax, Float & Shimmer — Zero JS)
module "gsap" (version: "1.0.0", author: "SpaceBrowser Standard Library") {
    @preset "gsap_bounce" { motion: "fade_up" ease: "bounce" duration: "850ms" distance: "36px" once: "true" }
    @preset "gsap_elastic" { motion: "fade_up" ease: "elastic" duration: "920ms" distance: "30px" once: "true" }
    @preset "gsap_back" { motion: "fade_up" ease: "back" duration: "680ms" distance: "28px" once: "true" }
    @preset "gsap_stagger" { motion: "fade_up" ease: "cubic" duration: "540ms" delay: "140ms" distance: "24px" once: "true" }
    @preset "gsap_float" { motion: "float" distance: "8px" speed: "3.0s" }
    @preset "gsap_parallax" { motion: "parallax" distance: "32px" }
    @preset "gsap_shimmer" { motion: "shimmer" speed: "2.4s" }
    @preset "gsap_scroll_progress" { motion: "scroll_progress" }
}
"#;

/// Built-in Bootstrap.js `.scm` module (`modules/bootstrap.scm`).
pub const STD_BOOTSTRAP_SCM: &str = r#"// Space Code Module: bootstrap.scm (Bootstrap.js Interactive UI Presets — Zero JS)
module "bootstrap" (version: "1.0.0", author: "SpaceBrowser Standard Library") {
    @preset "bs_accordion" { motion: "fade_up" ease: "cubic" duration: "320ms" distance: "10px" once: "true" }
    @preset "bs_modal_fade" { motion: "fade_in" duration: "280ms" once: "true" }
    @preset "bs_toast" { motion: "slide_right" ease: "back" duration: "360ms" distance: "28px" once: "true" }
    @preset "bs_hover_card" { motion: "hover_lift" lift: "5px" }
    @preset "bs_pulse_badge" { motion: "pulse_glow" speed: "2.0s" }
}
"#;

/// Built-in Moment.js `.scm` module (`modules/moment.scm`).
pub const STD_MOMENT_SCM: &str = r#"// Space Code Module: moment.scm (Moment.js Clocks, Dates, Countdowns & Relative Time — Zero JS)
module "moment" (version: "1.0.0", author: "SpaceBrowser Standard Library") {
    @preset "moment_clock" { motion: "moment_clock" format: "HH:mm:ss" }
    @preset "moment_date" { motion: "moment_date" format: "YYYY-MM-DD" }
    @preset "moment_datetime" { motion: "moment_clock" format: "YYYY-MM-DD HH:mm:ss" }
    @preset "moment_countdown" { motion: "moment_countdown" target: "2027-01-01 00:00:00" }
    @preset "moment_from_now" { motion: "moment_from_now" target: "2026-11-20 00:00:00" }
}
"#;

/// Built-in jQuery.js `.scm` module (`modules/jquery.scm`).
pub const STD_JQUERY_SCM: &str = r#"// Space Code Module: jquery.scm (jQuery Everyday Website Utilities — Zero JS)
module "jquery" (version: "1.0.0", author: "SpaceBrowser Standard Library") {
    @preset "jq_fade_toggle" { motion: "fade_in" duration: "340ms" once: "true" }
    @preset "jq_slide_toggle" { motion: "fade_up" duration: "360ms" distance: "16px" once: "true" }
    @preset "jq_copy_text" { motion: "copy_text" }
    @preset "jq_back_to_top" { motion: "back_to_top" }
}
"#;

/// Built-in Book & Magazine Page-Turn `.scm` module (`modules/pageturn.scm`).
pub const STD_PAGETURN_SCM: &str = r#"// Space Code Module: pageturn.scm (Realistic Book Page-Turn Transition — Zero JS)
module "pageturn" (version: "1.0.0", author: "SpaceBrowser Standard Library") {
    @preset "page_turn_next" { motion: "page_turn_next" duration: "680ms" ease: "cubic" }
    @preset "page_turn_prev" { motion: "page_turn_prev" duration: "680ms" ease: "cubic" }
    @preset "page_turn_curl" { motion: "page_turn_curl" duration: "900ms" ease: "cubic" }
    @preset "page_turn_fast" { motion: "page_turn_next" duration: "420ms" ease: "cubic" }
}
"#;

/// Built-in Futuristic Shaped & Free-Form Hotspots `.scm` module (`modules/hotspots.scm`).
pub const STD_HOTSPOTS_SCM: &str = r#"// Space Code Module: hotspots.scm (Circle, Triangle, Hexagon & Free-Form Polygon Hotspots — Zero JS)
module "hotspots" (version: "1.0.0", author: "SpaceBrowser Standard Library") {
    @preset "hs_circle" { shape: "circle" pulse: "true" glow: "true" }
    @preset "hs_radar" { shape: "circle" pulse: "true" radar: "true" glow: "true" }
    @preset "hs_triangle" { shape: "triangle" pulse: "true" glow: "true" }
    @preset "hs_diamond" { shape: "diamond" pulse: "true" glow: "true" }
    @preset "hs_hexagon" { shape: "hexagon" pulse: "true" glow: "true" }
    @preset "hs_polygon" { shape: "polygon" pulse: "true" glow: "true" }
}
"#;

/// Built-in Vanilla Colorful-style HSV/Hex Color Picker `.scm` module (`modules/colorful.scm`).
pub const STD_COLORFUL_SCM: &str = r#"// Space Code Module: colorful.scm (Vanilla Colorful-Style HSV & Hex Color Picker — Zero JS)
module "colorful" (version: "1.0.0", author: "SpaceBrowser Standard Library") {
    @preset "color_picker" { motion: "color_picker" target: "theme.accent" }
    @preset "theme_accent_picker" { motion: "color_picker" target: "theme.accent" }
    @preset "theme_bg_picker" { motion: "color_picker" target: "theme.background" }
    @preset "theme_surface_picker" { motion: "color_picker" target: "theme.surface" }
    @preset "color_swatches" { motion: "color_swatches" target: "theme.accent" }
}
"#;

/// Built-in Selective Heading Drop Shadow `.scm` module (`modules/heading_shadow.scm`).
pub const STD_HEADING_SHADOW_SCM: &str = r#"// Space Code Module: heading_shadow.scm (Selective Heading Drop Shadows — Zero JS)
module "heading_shadow" (version: "1.0.0", author: "SpaceBrowser Standard Library") {
    @preset "heading_shadow" { shadow_mode: "static" offset_x: "2px" offset_y: "4px" blur: "6px" color: "rgba(0, 0, 0, 0.45)" }
    @preset "heading_shadow_mouse" { shadow_mode: "mouse" blur: "8px" color: "rgba(0, 0, 0, 0.48)" }
    @preset "heading_shadow_3d" { shadow_mode: "layered_3d" offset_x: "1px" offset_y: "1px" layers: "6" color: "accent" }
    @preset "heading_shadow_neon" { shadow_mode: "neon" blur: "10px" color: "accent" }
}
"#;

/// Built-in VST / Hardware Music Plugin Console UI `.scm` module (`modules/studio_ui.scm`).
pub const STD_STUDIO_UI_SCM: &str = r#"// Space Code Module: studio_ui.scm (VST / Hardware Music Plugin Console UI — Zero JS)
module "studio_ui" (version: "1.0.0", author: "SpaceBrowser Standard Library") {
    @preset "studio_nav" { motion: "studio_nav" theme: "studio_cyan" }
    @preset "studio_switch" { motion: "studio_switch" theme: "studio_cyan" }
    @preset "studio_theme_switcher" { motion: "studio_theme_switcher" }
}
"#;

/// Built-in Space Universe N-Body Gravitational Simulator `.scm` module (`modules/universe.scm`).
pub const STD_UNIVERSE_SCM: &str = r#"// Space Code Module: universe.scm (Full Native Rust N-Body Gravitational Simulator — Zero JS)
module "universe" (version: "1.0.0", author: "SpaceBrowser Standard Library") {
    @preset "space_universe" { motion: "space_universe" height: "720px" }
}
"#;

/// Hardware faceplate & backlit switch palette for `modules/studio_ui.scm`.
#[derive(Debug, Clone, Copy)]
pub struct StudioHardwarePalette {
    pub id: &'static str,
    pub label: &'static str,
    pub accent: (u8, u8, u8),
    pub chassis_top: (u8, u8, u8),
    pub chassis_mid: (u8, u8, u8),
    pub chassis_bot: (u8, u8, u8),
    pub well_bg: (u8, u8, u8),
    pub btn_top: (u8, u8, u8),
    pub btn_bot: (u8, u8, u8),
    pub text_idle: (u8, u8, u8),
    pub text_active: (u8, u8, u8),
}

pub const STUDIO_HARDWARE_THEMES: [StudioHardwarePalette; 7] = [
    StudioHardwarePalette {
        id: "vintage_amber",
        label: "Vintage Amber",
        accent: (245, 158, 11),
        chassis_top: (46, 40, 34),
        chassis_mid: (28, 24, 20),
        chassis_bot: (16, 14, 12),
        well_bg: (11, 10, 9),
        btn_top: (62, 54, 46),
        btn_bot: (38, 33, 28),
        text_idle: (186, 170, 150),
        text_active: (255, 248, 235),
    },
    StudioHardwarePalette {
        id: "studio_cyan",
        label: "Studio Cyan",
        accent: (56, 189, 248),
        chassis_top: (44, 48, 56),
        chassis_mid: (27, 30, 36),
        chassis_bot: (18, 20, 24),
        well_bg: (13, 15, 18),
        btn_top: (58, 63, 74),
        btn_bot: (37, 40, 48),
        text_idle: (148, 163, 184),
        text_active: (248, 250, 252),
    },
    StudioHardwarePalette {
        id: "brushed_silver",
        label: "Brushed Silver",
        accent: (14, 165, 233),
        chassis_top: (218, 222, 229),
        chassis_mid: (186, 193, 204),
        chassis_bot: (148, 156, 168),
        well_bg: (76, 82, 92),
        btn_top: (236, 240, 246),
        btn_bot: (196, 202, 212),
        text_idle: (34, 41, 52),
        text_active: (12, 18, 28),
    },
    StudioHardwarePalette {
        id: "neon_acid",
        label: "Neon Acid",
        accent: (163, 230, 53),
        chassis_top: (34, 39, 31),
        chassis_mid: (21, 24, 19),
        chassis_bot: (11, 13, 10),
        well_bg: (8, 10, 7),
        btn_top: (47, 54, 42),
        btn_bot: (28, 33, 25),
        text_idle: (163, 179, 150),
        text_active: (244, 255, 224),
    },
    StudioHardwarePalette {
        id: "dark_space",
        label: "Dark Space",
        accent: (168, 85, 247),
        chassis_top: (33, 28, 52),
        chassis_mid: (19, 16, 32),
        chassis_bot: (10, 8, 18),
        well_bg: (7, 6, 14),
        btn_top: (48, 41, 74),
        btn_bot: (27, 23, 44),
        text_idle: (168, 162, 200),
        text_active: (245, 243, 255),
    },
    StudioHardwarePalette {
        id: "country_greens",
        label: "Country Greens",
        accent: (34, 197, 94),
        chassis_top: (31, 46, 36),
        chassis_mid: (19, 30, 23),
        chassis_bot: (11, 18, 14),
        well_bg: (8, 13, 10),
        btn_top: (44, 64, 50),
        btn_bot: (26, 39, 30),
        text_idle: (152, 184, 162),
        text_active: (236, 253, 245),
    },
    StudioHardwarePalette {
        id: "sky_blue",
        label: "Sky Blue",
        accent: (96, 165, 250),
        chassis_top: (37, 50, 72),
        chassis_mid: (23, 33, 49),
        chassis_bot: (14, 21, 33),
        well_bg: (10, 15, 24),
        btn_top: (52, 70, 98),
        btn_bot: (32, 44, 64),
        text_idle: (164, 188, 218),
        text_active: (239, 246, 255),
    },
];

pub fn studio_hardware_palette(id: &str) -> StudioHardwarePalette {
    let lc = id.trim().to_ascii_lowercase().replace(' ', "_");
    STUDIO_HARDWARE_THEMES
        .iter()
        .copied()
        .find(|p| p.id == lc)
        .unwrap_or(STUDIO_HARDWARE_THEMES[1])
}

/// Resolved selective drop shadow for an explicitly tagged heading (`h1`..`h6`).
#[derive(Debug, Clone)]
pub struct ResolvedHeadingShadow {
    /// `"static"`, `"mouse"`, `"layered_3d"`, or `"neon"`.
    pub mode: String,
    pub offset_x: f32,
    pub offset_y: f32,
    pub blur: f32,
    pub layers: usize,
    /// Optional color string (`"accent"` syncs live with `@theme.accent`).
    pub color: Option<String>,
}

/// Resolved geometric shape & HUD styling for an `<image_map>` `<hotspot>` node.
#[derive(Debug, Clone)]
pub struct ResolvedHotspotShape {
    /// `"rect"`, `"circle"`, `"ellipse"`, `"triangle"`, `"diamond"`, `"hexagon"`, or `"polygon"`.
    pub shape: String,
    /// Optional custom free-form polygon vertices in normalized `0.0..=1.0` image coordinates.
    pub points: Vec<(f32, f32)>,
    /// Animated neon pulse halo around the shape.
    pub pulse: bool,
    /// Rotating sci-fi radar sweep line (for circular/radar hotspots).
    pub radar: bool,
    /// Subtle glowing vertex/outline highlight.
    pub glow: bool,
}

impl Default for ResolvedHotspotShape {
    fn default() -> Self {
        Self {
            shape: "rect".to_string(),
            points: Vec::new(),
            pulse: false,
            radar: false,
            glow: false,
        }
    }
}

/// Resolved motion / animation behavior for a single `.space` node.
#[derive(Debug, Clone, Default)]
pub struct ResolvedMotion {
    /// Behavior kind: `"fade_up"`, `"fade_in"`, `"slide_left"`, `"slide_right"`,
    /// `"count_up"`, `"marquee"`, `"hover_lift"`, `"pulse_glow"`, `"typewriter"`,
    /// `"float"`, `"parallax"`, `"shimmer"`, `"scroll_progress"`,
    /// `"moment_clock"`, `"moment_date"`, `"moment_countdown"`, `"moment_from_now"`,
    /// `"copy_text"`, `"back_to_top"`.
    pub kind: String,
    /// Easing curve: `"cubic"`, `"bounce"`, `"elastic"`, `"back"`, `"linear"`.
    pub ease: String,
    /// Duration in seconds (default `0.56`).
    pub duration_secs: f32,
    /// Delay in seconds before starting after scroll-into-view (default `0.0`).
    pub delay_secs: f32,
    /// Slide/float/parallax distance in logical px (default `24.0`).
    pub distance_px: f32,
    /// Speed parameter: px/sec for `marquee`, seconds/cycle for `pulse_glow`/`float`/`shimmer`, ms/char for `typewriter`.
    pub speed: f32,
    /// Whether scroll-into-view plays only once (default `true`).
    pub once: bool,
    /// Optional Moment.js format string (e.g. `"YYYY-MM-DD HH:mm:ss"`).
    pub format: Option<String>,
    /// Optional target string (Moment.js ISO date/time or jQuery copy payload).
    pub target: Option<String>,
}

/// Registry of loaded `.scm` Space Code Modules and their `@preset` definitions for the active document.
#[derive(Debug, Clone, Default)]
pub struct ScmRegistry {
    pub loaded_sources: Vec<String>,
    pub presets: HashMap<String, HashMap<String, String>>,
    pub warnings: Vec<String>,
}

impl ScmRegistry {
    /// Scans top-level `@module` / `module` / `@use` nodes in `root` and loads every referenced `.scm` file
    /// (falling back to built-in standard modules like `modules/motion.scm` or `std/motion.scm`).
    pub fn load_from_ast(root: &SmlNode, base_dir: Option<&Path>) -> Self {
        let mut reg = Self::default();
        for child in &root.children {
            let kind_lc = child.kind.to_ascii_lowercase();
            if matches!(kind_lc.as_str(), "@module" | "module" | "@use" | "use" | "@import" | "import") {
                if let Some(src) = child
                    .raw_prop_clean("src")
                    .or_else(|| child.raw_prop_clean("file"))
                    .or_else(|| child.title.clone())
                {
                    let trimmed = src.trim();
                    if !trimmed.is_empty() {
                        reg.load_module_source(trimmed, base_dir);
                    }
                }
                // Also allow inline `@preset` definitions directly inside a `module { ... }` block
                reg.extract_presets_from_node(child);
            } else if kind_lc == "@preset" {
                reg.register_preset_node(child);
            }
        }
        reg
    }

    pub fn load_module_source(&mut self, raw_src: &str, base_dir: Option<&Path>) {
        if self.loaded_sources.iter().any(|s| s == raw_src) {
            return;
        }
        self.loaded_sources.push(raw_src.to_string());

        let disk_text = Self::read_scm_from_disk(raw_src, base_dir);
        let source_text = if let Some(txt) = disk_text {
            txt
        } else {
            let lc = raw_src.to_ascii_lowercase();
            if lc.ends_with("motion.scm") || lc == "motion" || lc == "std/motion" {
                STD_MOTION_SCM.to_string()
            } else if lc.ends_with("ui_fx.scm") || lc == "ui_fx" || lc == "std/ui_fx" {
                STD_UI_FX_SCM.to_string()
            } else if lc.ends_with("gsap.scm") || lc == "gsap" || lc == "std/gsap" {
                STD_GSAP_SCM.to_string()
            } else if lc.ends_with("bootstrap.scm") || lc == "bootstrap" || lc == "std/bootstrap" {
                STD_BOOTSTRAP_SCM.to_string()
            } else if lc.ends_with("moment.scm") || lc == "moment" || lc == "std/moment" {
                STD_MOMENT_SCM.to_string()
            } else if lc.ends_with("jquery.scm") || lc == "jquery" || lc == "std/jquery" {
                STD_JQUERY_SCM.to_string()
            } else if lc.ends_with("pageturn.scm") || lc == "pageturn" || lc == "std/pageturn" {
                STD_PAGETURN_SCM.to_string()
            } else if lc.ends_with("hotspots.scm") || lc == "hotspots" || lc == "std/hotspots" {
                STD_HOTSPOTS_SCM.to_string()
            } else if lc.ends_with("colorful.scm") || lc == "colorful" || lc == "std/colorful" {
                STD_COLORFUL_SCM.to_string()
            } else if lc.ends_with("heading_shadow.scm")
                || lc == "heading_shadow"
                || lc == "std/heading_shadow"
            {
                STD_HEADING_SHADOW_SCM.to_string()
            } else if lc.ends_with("studio_ui.scm")
                || lc == "studio_ui"
                || lc == "std/studio_ui"
            {
                STD_STUDIO_UI_SCM.to_string()
            } else if lc.ends_with("universe.scm")
                || lc == "universe"
                || lc == "std/universe"
            {
                STD_UNIVERSE_SCM.to_string()
            } else {
                self.warnings
                    .push(format!("Could not locate .scm module '{}'", raw_src));
                return;
            }
        };

        let mut parser = SmlParser::new(&source_text);
        let ast = match parser.parse_document() {
            Ok(doc) => doc,
            Err(_) => {
                let mut lossy = SmlParser::new(&source_text);
                lossy.parse_document_lossy().0
            }
        };
        self.extract_presets_from_node(&ast);
    }

    fn read_scm_from_disk(raw_src: &str, base_dir: Option<&Path>) -> Option<String> {
        let p = Path::new(raw_src);
        let mut candidates: Vec<PathBuf> = Vec::new();
        if p.is_absolute() {
            candidates.push(p.to_path_buf());
        } else {
            if let Some(bd) = base_dir {
                candidates.push(bd.join(p));
                candidates.push(bd.join("media").join(p));
                if let Some(parent) = bd.parent() {
                    candidates.push(parent.join(p));
                    candidates.push(parent.join("media").join(p));
                }
            }
            if let Ok(exe) = std::env::current_exe() {
                if let Some(macos_dir) = exe.parent() {
                    candidates.push(macos_dir.join(p));
                    candidates.push(macos_dir.join("media").join(p));
                    if let Some(contents_dir) = macos_dir.parent() {
                        let res_dir = contents_dir.join("Resources");
                        candidates.push(res_dir.join(p));
                        candidates.push(res_dir.join("media").join(p));
                    }
                }
            }
            if let Ok(cwd) = std::env::current_dir() {
                candidates.push(cwd.join(p));
                candidates.push(cwd.join("media").join(p));
            }
        }
        for c in candidates {
            if c.is_file() {
                if let Ok(bytes) = std::fs::read(&c) {
                    return Some(String::from_utf8_lossy(&bytes).into_owned());
                }
            }
        }
        None
    }

    fn extract_presets_from_node(&mut self, node: &SmlNode) {
        if node.kind.eq_ignore_ascii_case("@preset") || node.kind.eq_ignore_ascii_case("preset") {
            self.register_preset_node(node);
        }
        for c in &node.children {
            self.extract_presets_from_node(c);
        }
    }

    fn register_preset_node(&mut self, node: &SmlNode) {
        let Some(name) = node
            .title
            .as_deref()
            .or_else(|| node.attrs.get("name").map(|s| s.as_str()))
            .map(|s| s.trim().to_ascii_lowercase())
            .filter(|s| !s.is_empty())
        else {
            return;
        };
        let mut props = HashMap::new();
        for (k, v) in &node.attrs {
            props.insert(k.to_ascii_lowercase(), v.trim().trim_matches('"').to_string());
        }
        for (k, v) in &node.props {
            props.insert(k.to_ascii_lowercase(), v.trim().trim_matches('"').to_string());
        }
        self.presets.insert(name, props);
    }

    /// Returns `true` when the active document imports `modules/pageturn.scm` or defines a
    /// `page_turn_*` preset, enabling automatic 60 FPS book page-turn transitions on link clicks.
    pub fn has_page_turn_module(&self) -> bool {
        self.loaded_sources
            .iter()
            .any(|s| s.to_ascii_lowercase().contains("pageturn"))
            || self.presets.contains_key("page_turn_next")
            || self.presets.contains_key("page_turn_curl")
    }

    /// Resolves a selective heading drop shadow ONLY when the heading explicitly opts in via
    /// `use: "heading_shadow*"` (or `shadow_mode: "..."`). Headings without it return `None`.
    pub fn resolve_heading_shadow(&self, node: &SmlNode) -> Option<ResolvedHeadingShadow> {
        if !matches!(
            node.kind.as_str(),
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "heading"
        ) {
            return None;
        }
        let preset_name = node
            .raw_prop_clean("use")
            .or_else(|| node.raw_prop_clean("preset"))
            .map(|s| s.trim().to_ascii_lowercase());
        let preset_map = preset_name.as_deref().and_then(|n| self.presets.get(n));

        let get_str = |key: &str| -> Option<String> {
            node.raw_prop_clean(key)
                .or_else(|| preset_map.and_then(|m| m.get(key).cloned()))
        };

        let mode = get_str("shadow_mode")
            .map(|s| s.trim().to_ascii_lowercase())
            .filter(|s| !s.is_empty())?;

        let offset_x = get_str("offset_x")
            .and_then(|v| parse_px_num(&v))
            .unwrap_or(2.0_f32)
            .clamp(-40.0_f32, 40.0_f32);
        let offset_y = get_str("offset_y")
            .and_then(|v| parse_px_num(&v))
            .unwrap_or(4.0_f32)
            .clamp(-40.0_f32, 40.0_f32);
        let blur = get_str("blur")
            .and_then(|v| parse_px_num(&v))
            .unwrap_or(6.0_f32)
            .clamp(0.0_f32, 24.0_f32);
        let layers = get_str("layers")
            .and_then(|v| v.trim().parse::<usize>().ok())
            .unwrap_or(6)
            .clamp(2, 12);
        let color = get_str("shadow_color").or_else(|| {
            // Only read `color` from preset so a heading's own `color:` still controls its foreground text
            preset_map.and_then(|m| m.get("color").cloned())
        });

        Some(ResolvedHeadingShadow {
            mode,
            offset_x,
            offset_y,
            blur,
            layers,
            color,
        })
    }

    /// Resolves shape, free-form polygon vertices, and sci-fi HUD flags for an `<image_map>` `<hotspot>`.
    pub fn resolve_hotspot_shape(&self, hs: &SmlNode) -> ResolvedHotspotShape {
        let preset_name = hs
            .raw_prop_clean("use")
            .or_else(|| hs.raw_prop_clean("preset"))
            .map(|s| s.trim().to_ascii_lowercase());
        let preset_map = preset_name.as_deref().and_then(|n| self.presets.get(n));

        let get_str = |key: &str| -> Option<String> {
            hs.raw_prop_clean(key)
                .or_else(|| preset_map.and_then(|m| m.get(key).cloned()))
        };

        let raw_shape = get_str("shape")
            .map(|s| s.trim().to_ascii_lowercase())
            .filter(|s| !s.is_empty());

        let points = get_str("points")
            .or_else(|| get_str("coords"))
            .map(|p| parse_polygon_points(&p))
            .unwrap_or_default();

        let shape = match raw_shape.as_deref() {
            Some("circle") | Some("round") | Some("radar") => "circle".to_string(),
            Some("ellipse") | Some("oval") => "ellipse".to_string(),
            Some("triangle") | Some("tri") => "triangle".to_string(),
            Some("diamond") | Some("rhombus") => "diamond".to_string(),
            Some("hexagon") | Some("hex") => "hexagon".to_string(),
            Some("polygon") | Some("poly") | Some("freeform") | Some("custom") => {
                "polygon".to_string()
            }
            _ if points.len() >= 3 => "polygon".to_string(),
            _ => "rect".to_string(),
        };

        let pulse = get_str("pulse")
            .map(|v| v.eq_ignore_ascii_case("true"))
            .unwrap_or(false);
        let radar = get_str("radar")
            .map(|v| v.eq_ignore_ascii_case("true"))
            .unwrap_or(false);
        let glow = get_str("glow")
            .map(|v| v.eq_ignore_ascii_case("true"))
            .unwrap_or(shape != "rect");

        ResolvedHotspotShape {
            shape,
            points,
            pulse,
            radar,
            glow,
        }
    }

    /// Resolves any active `.scm` preset (`use: "..."`) or direct `motion: "..."` attribute on `node`.
    pub fn resolve_motion(&self, node: &SmlNode) -> Option<ResolvedMotion> {
        let explicit_use = node
            .raw_prop_clean("use")
            .or_else(|| node.raw_prop_clean("preset"))
            .map(|s| s.trim().to_ascii_lowercase());
        if explicit_use.as_deref() == Some("none") {
            return None;
        }
        let preset_name = explicit_use.or_else(|| {
            if matches!(node.kind.as_str(), "navbar" | "nav")
                && node.raw_prop_clean("motion").is_none()
                && self.presets.contains_key("studio_nav")
            {
                Some("studio_nav".to_string())
            } else {
                None
            }
        });

        let preset_map = preset_name.as_deref().and_then(|n| self.presets.get(n));

        let direct_motion = node
            .raw_prop_clean("motion")
            .or_else(|| node.raw_prop_clean("animate"))
            .map(|s| s.trim().to_ascii_lowercase());

        let kind = direct_motion
            .or_else(|| preset_map.and_then(|m| m.get("motion")).cloned())
            .or_else(|| match preset_name.as_deref() {
                Some("studio_nav" | "studio_switch" | "studio_theme_switcher") => {
                    preset_name.clone()
                }
                _ => None,
            })?;

        if kind.is_empty() || kind == "none" {
            return None;
        }

        let get_str = |key: &str| -> Option<String> {
            node.raw_prop_clean(key)
                .or_else(|| preset_map.and_then(|m| m.get(key).cloned()))
        };

        let duration_secs = get_str("duration")
            .and_then(|v| parse_time_secs(&v))
            .unwrap_or_else(|| match kind.as_str() {
                "count_up" => 1.2_f32,
                _ => 0.56_f32,
            })
            .clamp(0.08_f32, 8.0_f32);

        let delay_secs = get_str("delay")
            .and_then(|v| parse_time_secs(&v))
            .unwrap_or(0.0_f32)
            .clamp(0.0_f32, 5.0_f32);

        let distance_px = get_str("distance")
            .or_else(|| get_str("lift"))
            .and_then(|v| parse_px_num(&v))
            .unwrap_or_else(|| if kind == "hover_lift" { 5.0_f32 } else { 24.0_f32 })
            .clamp(2.0_f32, 120.0_f32);

        let speed = get_str("speed")
            .and_then(|v| {
                let vl = v.trim().to_ascii_lowercase();
                if vl.ends_with("ms") {
                    vl.trim_end_matches("ms").trim().parse::<f32>().ok()
                } else if vl.ends_with("px") {
                    vl.trim_end_matches("px").trim().parse::<f32>().ok()
                } else if vl.ends_with('s') {
                    vl.trim_end_matches('s').trim().parse::<f32>().ok()
                } else {
                    vl.parse::<f32>().ok()
                }
            })
            .unwrap_or_else(|| match kind.as_str() {
                "marquee" => 52.0_f32,
                "pulse_glow" => 2.2_f32,
                "typewriter" => 34.0_f32,
                _ => 1.0_f32,
            });

        let ease = get_str("ease")
            .or_else(|| get_str("easing"))
            .map(|v| v.trim().to_ascii_lowercase())
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| "cubic".to_string());

        let once = get_str("once")
            .map(|v| !v.eq_ignore_ascii_case("false"))
            .unwrap_or(true);

        let format = get_str("format");
        let target = get_str("target")
            .or_else(|| get_str("bind"))
            .or_else(|| get_str("copy"));

        Some(ResolvedMotion {
            kind,
            ease,
            duration_secs,
            delay_secs,
            distance_px,
            speed,
            once,
            format,
            target,
        })
    }
}

/// Parses `"560ms"`, `"0.6s"`, or `"500"` (ms) into seconds.
pub fn parse_time_secs(raw: &str) -> Option<f32> {
    let s = raw.trim().to_ascii_lowercase();
    if let Some(ms) = s.strip_suffix("ms") {
        ms.trim().parse::<f32>().ok().map(|v| v / 1000.0_f32)
    } else if let Some(sec) = s.strip_suffix('s') {
        sec.trim().parse::<f32>().ok()
    } else {
        s.parse::<f32>().ok().map(|v| if v > 15.0 { v / 1000.0 } else { v })
    }
}

fn parse_px_num(raw: &str) -> Option<f32> {
    raw.trim()
        .to_ascii_lowercase()
        .trim_end_matches("px")
        .trim()
        .parse::<f32>()
        .ok()
}

/// Smooth Framer Motion-style cubic ease-out (`1 - (1 - t)^3`).
pub fn ease_out_cubic(t: f32) -> f32 {
    let c = t.clamp(0.0_f32, 1.0_f32);
    1.0_f32 - (1.0_f32 - c).powi(3)
}

/// GSAP-style ease-out bounce.
pub fn ease_out_bounce(t: f32) -> f32 {
    let x = t.clamp(0.0_f32, 1.0_f32);
    let n1 = 7.5625_f32;
    let d1 = 2.75_f32;
    if x < 1.0_f32 / d1 {
        n1 * x * x
    } else if x < 2.0_f32 / d1 {
        let u = x - 1.5_f32 / d1;
        n1 * u * u + 0.75_f32
    } else if x < 2.5_f32 / d1 {
        let u = x - 2.25_f32 / d1;
        n1 * u * u + 0.9375_f32
    } else {
        let u = x - 2.625_f32 / d1;
        n1 * u * u + 0.984375_f32
    }
}

/// GSAP-style ease-out elastic (springy overshoot).
pub fn ease_out_elastic(t: f32) -> f32 {
    let x = t.clamp(0.0_f32, 1.0_f32);
    if x <= 0.0_f32 {
        return 0.0_f32;
    }
    if x >= 1.0_f32 {
        return 1.0_f32;
    }
    let c4 = (2.0_f32 * std::f32::consts::PI) / 3.0_f32;
    2.0_f32.powf(-10.0_f32 * x) * ((x * 10.0_f32 - 0.75_f32) * c4).sin() + 1.0_f32
}

/// GSAP-style ease-out back (subtle crisp overshoot).
pub fn ease_out_back(t: f32) -> f32 {
    let x = t.clamp(0.0_f32, 1.0_f32);
    let c1 = 1.70158_f32;
    let c3 = c1 + 1.0_f32;
    1.0_f32 + c3 * (x - 1.0_f32).powi(3) + c1 * (x - 1.0_f32).powi(2)
}

/// Dispatches GSAP / Framer Motion easing curves (`cubic`, `bounce`, `elastic`, `back`, `linear`).
pub fn apply_easing(ease: &str, t: f32) -> f32 {
    match ease {
        "bounce" => ease_out_bounce(t),
        "elastic" => ease_out_elastic(t),
        "back" => ease_out_back(t),
        "linear" => t.clamp(0.0_f32, 1.0_f32),
        _ => ease_out_cubic(t),
    }
}

/// Current UTC Unix timestamp in whole seconds (zero external crate dependency).
pub fn unix_now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Howard Hinnant's civil-from-days algorithm: days since 1970-01-01 -> (year, month 1..12, day 1..31).
fn civil_from_days(z: i64) -> (i32, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = (y + if m <= 2 { 1 } else { 0 }) as i32;
    (year, m as u32, d as u32)
}

/// Howard Hinnant's days-from-civil algorithm: (year, month 1..12, day 1..31) -> days since 1970-01-01.
fn days_from_civil(year: i32, month: u32, day: u32) -> i64 {
    let y = (year as i64) - if month <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = (y - era * 400) as u64;
    let m = month as u64;
    let d = day as u64;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + (doe as i64) - 719_468
}

/// Parses `"YYYY-MM-DD"` or `"YYYY-MM-DD HH:mm:ss"` (or `'T'` separator) into UTC Unix seconds.
pub fn parse_iso_to_unix(raw: &str) -> Option<i64> {
    let s = raw.trim().trim_end_matches('Z');
    let (date_part, time_part) = if let Some((d, t)) = s.split_once('T') {
        (d, Some(t))
    } else if let Some((d, t)) = s.split_once(' ') {
        (d, Some(t))
    } else {
        (s, None)
    };
    let mut dp = date_part.split('-');
    let y: i32 = dp.next()?.parse().ok()?;
    let m: u32 = dp.next()?.parse().ok()?;
    let d: u32 = dp.next()?.parse().ok()?;
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    let (hh, mm, ss) = if let Some(tp) = time_part {
        let mut t = tp.split(':');
        let hh: i64 = t.next().and_then(|v| v.parse().ok()).unwrap_or(0);
        let mm: i64 = t.next().and_then(|v| v.parse().ok()).unwrap_or(0);
        let ss: i64 = t.next().and_then(|v| v.parse().ok()).unwrap_or(0);
        (hh.clamp(0, 23), mm.clamp(0, 59), ss.clamp(0, 59))
    } else {
        (0, 0, 0)
    };
    Some(days_from_civil(y, m, d) * 86_400 + hh * 3600 + mm * 60 + ss)
}

/// Moment.js-compatible date/time formatter (`YYYY`, `MMMM`, `MMM`, `MM`, `DD`, `ddd`, `HH`, `mm`, `ss`).
pub fn format_moment_unix(unix_secs: i64, fmt: &str) -> String {
    let days = unix_secs.div_euclid(86_400);
    let secs_of_day = unix_secs.rem_euclid(86_400);
    let (y, m, d) = civil_from_days(days);
    let hh = secs_of_day / 3600;
    let mm = (secs_of_day % 3600) / 60;
    let ss = secs_of_day % 60;
    // 1970-01-01 was Thursday (4)
    let dow = (days + 4).rem_euclid(7) as usize;
    const DOW_SHORT: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
    const MON_SHORT: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    const MON_LONG: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    let mi = (m.saturating_sub(1) as usize).min(11);
    fmt.replace("YYYY", &format!("{:04}", y))
        .replace("MMMM", MON_LONG[mi])
        .replace("MMM", MON_SHORT[mi])
        .replace("MM", &format!("{:02}", m))
        .replace("DD", &format!("{:02}", d))
        .replace("ddd", DOW_SHORT[dow])
        .replace("HH", &format!("{:02}", hh))
        .replace("mm", &format!("{:02}", mm))
        .replace("ss", &format!("{:02}", ss))
}

/// Moment.js-style live countdown string (`"38d 12h 37m 52s"`).
pub fn format_moment_countdown(target_iso: &str, now_secs: i64) -> String {
    let Some(target) = parse_iso_to_unix(target_iso) else {
        return format!("Invalid target: {}", target_iso);
    };
    let rem = target - now_secs;
    if rem <= 0 {
        return "0d 00h 00m 00s (Live!)".to_string();
    }
    let days = rem / 86_400;
    let hours = (rem % 86_400) / 3600;
    let mins = (rem % 3600) / 60;
    let secs = rem % 60;
    format!("{}d {:02}h {:02}m {:02}s", days, hours, mins, secs)
}

/// Moment.js `fromNow()` relative time string (`"3 days ago"`, `"in 2 hours"`, `"just now"`).
pub fn format_moment_from_now(target_iso: &str, now_secs: i64) -> String {
    let Some(target) = parse_iso_to_unix(target_iso) else {
        return target_iso.to_string();
    };
    let diff = now_secs - target;
    let abs = diff.abs();
    let future = diff < 0;
    if abs < 45 {
        return "just now".to_string();
    }
    let (val, unit) = if abs < 3600 {
        let v = (abs / 60).max(1);
        (v, if v == 1 { "minute" } else { "minutes" })
    } else if abs < 86_400 {
        let v = abs / 3600;
        (v, if v == 1 { "hour" } else { "hours" })
    } else if abs < 2_592_000 {
        let v = abs / 86_400;
        (v, if v == 1 { "day" } else { "days" })
    } else if abs < 31_536_000 {
        let v = abs / 2_592_000;
        (v, if v == 1 { "month" } else { "months" })
    } else {
        let v = abs / 31_536_000;
        (v, if v == 1 { "year" } else { "years" })
    };
    if future {
        format!("in {} {}", val, unit)
    } else {
        format!("{} {} ago", val, unit)
    }
}

/// Interpolates a KPI counter string like `"$48B+"`, `"12M+"`, `"180+"`, or `"99.99%"`
/// from `0` to its target numeric value using progress `eased` in `0.0..=1.0`.
pub fn format_count_up_text(original: &str, eased: f32) -> String {
    if eased >= 0.999_f32 {
        return original.to_string();
    }
    let bytes = original.as_bytes();
    let mut start = None;
    let mut end = None;
    let mut saw_dot = false;
    for (i, &b) in bytes.iter().enumerate() {
        if b.is_ascii_digit() {
            if start.is_none() {
                start = Some(i);
            }
            end = Some(i + 1);
        } else if b == b'.' && start.is_some() && !saw_dot {
            saw_dot = true;
            end = Some(i + 1);
        } else if start.is_some() {
            break;
        }
    }
    let (Some(s), Some(e)) = (start, end) else {
        return original.to_string();
    };
    let num_str = &original[s..e];
    let Ok(target) = num_str.parse::<f64>() else {
        return original.to_string();
    };
    let cur = target * (eased.clamp(0.0_f32, 1.0_f32) as f64);
    let decimals = num_str
        .split_once('.')
        .map(|(_, frac)| frac.len())
        .unwrap_or(0);
    let formatted = if decimals > 0 {
        format!("{:.*}", decimals, cur)
    } else {
        format!("{}", cur.round() as i64)
    };
    format!("{}{}{}", &original[..s], formatted, &original[e..])
}

/// Parses free-form polygon points like `"10,60 40,56 42,80 6,82"` or `"10% 60%, 40% 56%"`
/// into normalized `(0.0..=1.0, 0.0..=1.0)` image-fraction coordinates.
pub fn parse_polygon_points(raw: &str) -> Vec<(f32, f32)> {
    let mut out = Vec::new();
    // Accept either space-separated `"x,y x,y"` or semicolon-separated `"x y; x y"`
    let normalized = raw.replace(';', " ");
    let mut loose_nums: Vec<f32> = Vec::new();
    for token in normalized.split_whitespace() {
        if let Some((a, b)) = token.split_once(',') {
            let ax = a.trim().trim_end_matches('%').parse::<f32>().ok();
            let by = b.trim().trim_end_matches('%').parse::<f32>().ok();
            if let (Some(x), Some(y)) = (ax, by) {
                let nx = if x > 1.0_f32 { x / 100.0_f32 } else { x };
                let ny = if y > 1.0_f32 { y / 100.0_f32 } else { y };
                out.push((nx.clamp(0.0_f32, 1.0_f32), ny.clamp(0.0_f32, 1.0_f32)));
            }
        } else if let Ok(v) = token.trim().trim_end_matches([',', '%']).parse::<f32>() {
            loose_nums.push(if v > 1.0_f32 { v / 100.0_f32 } else { v });
        }
    }
    if out.is_empty() && loose_nums.len() >= 6 {
        for pair in loose_nums.chunks_exact(2) {
            out.push((pair[0].clamp(0.0_f32, 1.0_f32), pair[1].clamp(0.0_f32, 1.0_f32)));
        }
    }
    out
}

/// Ray-casting point-in-polygon test (works for both convex and concave free-form polygons).
pub fn point_in_polygon(px: f32, py: f32, poly: &[(f32, f32)]) -> bool {
    let n = poly.len();
    if n < 3 {
        return false;
    }
    let mut inside = false;
    let mut j = n - 1;
    for i in 0..n {
        let (xi, yi) = poly[i];
        let (xj, yj) = poly[j];
        let intersects = ((yi > py) != (yj > py))
            && (px < (xj - xi) * (py - yi) / ((yj - yi).abs().max(1e-6_f32) * (yj - yi).signum()) + xi);
        if intersects {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// Exact point-in-ellipse / circle hit test.
pub fn point_in_ellipse(px: f32, py: f32, cx: f32, cy: f32, rx: f32, ry: f32) -> bool {
    if rx <= 0.5_f32 || ry <= 0.5_f32 {
        return false;
    }
    let dx = (px - cx) / rx;
    let dy = (py - cy) / ry;
    dx * dx + dy * dy <= 1.0_f32
}

/// Slices `original` to the number of revealed characters for a `typewriter` effect.
pub fn format_typewriter_text(original: &str, elapsed_secs: f32, ms_per_char: f32) -> (String, bool) {
    let total_chars = original.chars().count();
    let step_secs = (ms_per_char.clamp(8.0_f32, 300.0_f32)) / 1000.0_f32;
    let shown = ((elapsed_secs.max(0.0_f32) / step_secs).floor() as usize).min(total_chars);
    let done = shown >= total_chars;
    let slice: String = original.chars().take(shown).collect();
    (slice, done)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_scm_module_load_presets_and_motion_math() {
        let sml = r#"space "Motion Test" {
            @module { src: "modules/motion.scm" }
            card "Reveal Card" (use: "scroll_reveal", delay: "120ms") { "Hello" }
            h2 "$48B+" (use: "count_up")
            row (use: "marquee", speed: "64px") { badge "BTC" }
        }"#;
        let mut p = SmlParser::new(sml);
        let ast = p.parse_document().expect("parse sml");
        let reg = ScmRegistry::load_from_ast(&ast, None);

        assert!(reg.presets.contains_key("scroll_reveal"));
        assert!(reg.presets.contains_key("count_up"));
        assert!(reg.presets.contains_key("marquee"));

        let m_card = reg.resolve_motion(&ast.children[1]).expect("scroll_reveal");
        assert_eq!(m_card.kind, "fade_up");
        assert!((m_card.delay_secs - 0.12).abs() < 0.01);

        let m_kpi = reg.resolve_motion(&ast.children[2]).expect("count_up");
        assert_eq!(m_kpi.kind, "count_up");
        assert_eq!(format_count_up_text("$48B+", 0.0), "$0B+");
        assert_eq!(format_count_up_text("$48B+", 0.5), "$24B+");
        assert_eq!(format_count_up_text("$48B+", 1.0), "$48B+");
        assert_eq!(format_count_up_text("99.98%", 0.5), "49.99%");
        assert_eq!(format_count_up_text("99.99%", 1.0), "99.99%");

        let m_marq = reg.resolve_motion(&ast.children[3]).expect("marquee");
        assert_eq!(m_marq.kind, "marquee");
        assert!((m_marq.speed - 64.0).abs() < 0.1);
    }

    #[test]
    fn test_gsap_bootstrap_moment_jquery_scm_modules() {
        let sml = r#"space "Plugin Pack Test" {
            @module { src: "modules/gsap.scm" }
            @module { src: "modules/bootstrap.scm" }
            @module { src: "modules/moment.scm" }
            @module { src: "modules/jquery.scm" }
            card "Bounce" (use: "gsap_bounce") { "Hello" }
            card "Float" (use: "gsap_float") { "Hovering" }
            h2 "Clock" (use: "moment_clock", format: "YYYY-MM-DD HH:mm:ss")
            h3 "Launch" (use: "moment_countdown", target: "2027-01-01 00:00:00")
            card "Copy" (use: "jq_copy_text", copy: "cargo run") { "cargo run" }
            card "Toast" (use: "bs_toast") { "Saved!" }
        }"#;
        let mut p = SmlParser::new(sml);
        let ast = p.parse_document().expect("parse plugin pack");
        let reg = ScmRegistry::load_from_ast(&ast, None);

        let m_bounce = reg.resolve_motion(&ast.children[4]).expect("gsap_bounce");
        assert_eq!(m_bounce.kind, "fade_up");
        assert_eq!(m_bounce.ease, "bounce");
        assert!((apply_easing("bounce", 1.0) - 1.0).abs() < 0.001);
        assert!((apply_easing("elastic", 1.0) - 1.0).abs() < 0.001);

        let m_float = reg.resolve_motion(&ast.children[5]).expect("gsap_float");
        assert_eq!(m_float.kind, "float");

        let m_clock = reg.resolve_motion(&ast.children[6]).expect("moment_clock");
        assert_eq!(m_clock.kind, "moment_clock");
        assert_eq!(m_clock.format.as_deref(), Some("YYYY-MM-DD HH:mm:ss"));

        let t0 = parse_iso_to_unix("2026-11-23 12:00:00").expect("iso");
        assert_eq!(format_moment_unix(t0, "YYYY-MM-DD HH:mm:ss"), "2026-11-23 12:00:00");
        assert_eq!(
            format_moment_countdown("2026-11-24 14:30:05", t0),
            "1d 02h 30m 05s"
        );
        assert_eq!(format_moment_from_now("2026-11-20 12:00:00", t0), "3 days ago");

        let m_copy = reg.resolve_motion(&ast.children[8]).expect("jq_copy_text");
        assert_eq!(m_copy.kind, "copy_text");
        assert_eq!(m_copy.target.as_deref(), Some("cargo run"));

        let m_toast = reg.resolve_motion(&ast.children[9]).expect("bs_toast");
        assert_eq!(m_toast.kind, "slide_right");
        assert_eq!(m_toast.ease, "back");
    }

    #[test]
    fn test_all_zen_scm_demo_pages_parse_strictly_with_zero_warnings() {
        let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("media");
        for file in [
            "zen_scm_showcase.space",
            "zen_gsap_motion.space",
            "zen_bootstrap_ui.space",
            "zen_moment_dashboard.space",
            "zen_jquery_toolkit.space",
            "zen_pageturn_book.space",
            "zen_pageturn_ch2.space",
            "zen_pageturn_ch3.space",
            "zen_colorful_picker.space",
            "zen_heading_shadows.space",
            "zen_studio_console.space",
            "zen_space_universe.space",
        ] {
            let p = base.join(file);
            let src = std::fs::read_to_string(&p)
                .unwrap_or_else(|e| panic!("read {}: {}", file, e));
            let mut parser = SmlParser::new(&src);
            let ast = parser
                .parse_document()
                .unwrap_or_else(|e| panic!("strict parse failed for {}: {}", file, e));
            let reg = ScmRegistry::load_from_ast(&ast, Some(base.as_path()));
            assert!(
                reg.warnings.is_empty(),
                "unexpected .scm warnings in {}: {:?}",
                file,
                reg.warnings
            );
            assert!(
                !reg.presets.is_empty(),
                "expected loaded .scm presets in {}",
                file
            );
        }
    }

    #[test]
    fn test_hotspot_shapes_geometry_and_home_subpages_parse_strictly() {
        // Test free-form polygon parsing & ray-casting hit-testing
        let poly = parse_polygon_points("10,10 90,10 80,90 20,90");
        assert_eq!(poly.len(), 4);
        assert!(point_in_polygon(0.5, 0.5, &poly));
        assert!(!point_in_polygon(0.05, 0.5, &poly));
        assert!(point_in_ellipse(50.0, 50.0, 50.0, 50.0, 20.0, 20.0));
        assert!(!point_in_ellipse(75.0, 50.0, 50.0, 50.0, 20.0, 20.0));

        // Verify home.space & all 5 sister sub-pages parse strictly with zero .scm warnings
        let root_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        for file in [
            "home.space",
            "cinema.space",
            "stardust.space",
            "code.space",
            "ide-guide.space",
            "webring.space",
        ] {
            let p = root_dir.join(file);
            let src = std::fs::read_to_string(&p)
                .unwrap_or_else(|e| panic!("read {}: {}", file, e));
            let mut parser = SmlParser::new(&src);
            let ast = parser
                .parse_document()
                .unwrap_or_else(|e| panic!("strict parse failed for {}: {}", file, e));
            let reg = ScmRegistry::load_from_ast(&ast, Some(root_dir));
            assert!(
                reg.warnings.is_empty(),
                "unexpected .scm warnings in {}: {:?}",
                file,
                reg.warnings
            );
            assert!(
                reg.has_page_turn_module(),
                "expected pageturn.scm on {}",
                file
            );
        }

        // Verify all recoded Zen Garden Pages 6–13 .space files parse strictly with 0 .scm warnings
        let mut total_zen_files = 0usize;
        for pg in 6..=13 {
            let pg_dir = root_dir.join("media").join(format!("zengarden_pg{}", pg));
            for entry in std::fs::read_dir(&pg_dir).expect("read zengarden_pg") {
                let p = entry.unwrap().path();
                if p.extension().and_then(|e| e.to_str()) == Some("space") {
                    let src = std::fs::read_to_string(&p).unwrap();
                    let mut parser = SmlParser::new(&src);
                    let ast = parser
                        .parse_document()
                        .unwrap_or_else(|e| panic!("strict parse failed for {:?}: {}", p, e));
                    let reg = ScmRegistry::load_from_ast(&ast, Some(pg_dir.as_path()));
                    assert!(
                        reg.warnings.is_empty(),
                        "unexpected .scm warnings in {:?}: {:?}",
                        p,
                        reg.warnings
                    );
                    total_zen_files += 1;
                }
            }
        }
        assert!(total_zen_files >= 135, "expected >= 135 Zen Garden .space files, found {}", total_zen_files);
    }
}
