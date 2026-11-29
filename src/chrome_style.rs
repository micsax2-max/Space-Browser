use eframe::egui::{self, Color32, Painter, Pos2, Rect, RichText, Rounding, Stroke, Vec2};
use std::path::{Path, PathBuf};

/// Customizable Cosmic Neon Menu Bar & Browser Chrome Style.
/// Defaults to the "Internet 2 Cosmic Neon" theme approximating the SpaceBrowser v0.9 cosmic chrome.
#[derive(Debug, Clone, PartialEq)]
pub struct BrowserChromeStyle {
    pub preset_name: String,

    // Top Cosmic Header Backdrop
    pub header_bg_start: Color32,
    pub header_nebula_violet: Color32,
    pub header_nebula_cyan: Color32,
    pub header_bottom_border: Color32,
    pub show_nebula: bool,
    pub show_starfield: bool,
    pub header_bg_image_path: Option<String>,
    pub header_bg_image_dim: f32,
    pub apply_bg_image_to_navbar: bool,
    pub glow_intensity: f32,

    // Row 1 & Row 2 Toolbar Pill Colours
    pub pill_bg: Color32,
    pub pill_text: Color32,
    pub nav_icon_border: Color32,
    pub cyan_neon: Color32,
    pub violet_neon: Color32,
    pub fav_pill_neon: Color32,

    // Address Bar & Go Pill
    pub address_bg: Color32,
    pub address_border: Color32,
    pub address_text: Color32,
    pub go_fill: Color32,
    pub go_border: Color32,
    pub go_text: Color32,

    // Right Tool Accents (SQL, IDE, Studio)
    pub sql_neon: Color32,
    pub ide_gold: Color32,
    pub studio_neon: Color32,

    // Cosmic Page Navbar & Bottom Audio Dock
    pub cosmic_navbar_glow: bool,
    pub navbar_active_glow: Color32,
    pub dock_bg: Color32,
    pub dock_accent: Color32,

    // Optional Page @theme Override
    pub override_page_colours: bool,
    pub page_bg: Color32,
    pub page_surface: Color32,
    pub page_text: Color32,
    pub page_accent: Color32,

    // Custom Home Button Address & SpacePages Toggle for User's Own .space Page
    pub custom_home_url: String,
    pub use_custom_spacepages: bool,
    pub custom_spacepages_url: String,
}

impl Default for BrowserChromeStyle {
    fn default() -> Self {
        Self::preset_internet2_cosmic()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RestyleAction {
    None,
    Changed,
    RequestLoadJsonDialog,
    RequestSaveJsonDialog,
    RequestPickBgImageDialog,
    StampIntoPageSml,
}

impl BrowserChromeStyle {
    pub fn preset_internet2_cosmic() -> Self {
        Self {
            preset_name: "Internet 2 Cosmic Neon".to_string(),
            header_bg_start: Color32::from_rgb(8, 10, 22),
            header_nebula_violet: Color32::from_rgb(58, 24, 98),
            header_nebula_cyan: Color32::from_rgb(16, 46, 86),
            header_bottom_border: Color32::from_rgb(56, 189, 248),
            show_nebula: false,
            show_starfield: false,
            header_bg_image_path: Some("media/Space.jpeg".to_string()),
            header_bg_image_dim: 0.22,
            apply_bg_image_to_navbar: false,
            glow_intensity: 0.85,

            pill_bg: Color32::from_rgba_unmultiplied(11, 16, 30, 222),
            pill_text: Color32::from_rgb(232, 242, 255),
            nav_icon_border: Color32::from_rgb(76, 92, 128),
            cyan_neon: Color32::from_rgb(56, 189, 248),
            violet_neon: Color32::from_rgb(168, 85, 247),
            fav_pill_neon: Color32::from_rgb(155, 92, 246),

            address_bg: Color32::from_rgb(6, 11, 22),
            address_border: Color32::from_rgb(56, 189, 248),
            address_text: Color32::from_rgb(224, 242, 254),
            go_fill: Color32::from_rgb(198, 120, 12),
            go_border: Color32::from_rgb(251, 191, 36),
            go_text: Color32::from_rgb(255, 251, 235),

            sql_neon: Color32::from_rgb(34, 211, 238),
            ide_gold: Color32::from_rgb(245, 158, 11),
            studio_neon: Color32::from_rgb(168, 85, 247),

            cosmic_navbar_glow: true,
            navbar_active_glow: Color32::from_rgb(251, 113, 133),
            dock_bg: Color32::from_rgb(9, 13, 24),
            dock_accent: Color32::from_rgb(56, 189, 248),

            override_page_colours: false,
            page_bg: Color32::from_rgb(5, 8, 17),
            page_surface: Color32::from_rgba_unmultiplied(11, 18, 34, 224),
            page_text: Color32::from_rgb(240, 246, 252),
            page_accent: Color32::from_rgb(56, 189, 248),

            custom_home_url: "space://home.space".to_string(),
            use_custom_spacepages: false,
            custom_spacepages_url: "space://conservatory.space".to_string(),
        }
    }

    pub fn effective_home_url(&self) -> &str {
        let trimmed = self.custom_home_url.trim();
        if trimmed.is_empty() {
            "space://home.space"
        } else {
            trimmed
        }
    }

    pub fn effective_spacepages_url(&self) -> &str {
        let trimmed = self.custom_spacepages_url.trim();
        if self.use_custom_spacepages && !trimmed.is_empty() {
            trimmed
        } else {
            "space://spacelist.space"
        }
    }

    pub fn preset_conservatory_gold() -> Self {
        Self {
            preset_name: "Conservatory Obsidian & Gold".to_string(),
            header_bg_start: Color32::from_rgb(12, 11, 14),
            header_nebula_violet: Color32::from_rgb(54, 38, 18),
            header_nebula_cyan: Color32::from_rgb(36, 28, 22),
            header_bottom_border: Color32::from_rgb(212, 175, 55),
            show_nebula: true,
            show_starfield: true,
            header_bg_image_path: None,
            header_bg_image_dim: 0.32,
            apply_bg_image_to_navbar: false,
            glow_intensity: 0.72,

            pill_bg: Color32::from_rgba_unmultiplied(20, 18, 22, 230),
            pill_text: Color32::from_rgb(245, 239, 224),
            nav_icon_border: Color32::from_rgb(110, 92, 58),
            cyan_neon: Color32::from_rgb(212, 175, 55),
            violet_neon: Color32::from_rgb(180, 134, 62),
            fav_pill_neon: Color32::from_rgb(212, 175, 55),

            address_bg: Color32::from_rgb(10, 9, 12),
            address_border: Color32::from_rgb(212, 175, 55),
            address_text: Color32::from_rgb(254, 243, 199),
            go_fill: Color32::from_rgb(180, 124, 24),
            go_border: Color32::from_rgb(250, 204, 21),
            go_text: Color32::from_rgb(255, 251, 235),

            sql_neon: Color32::from_rgb(56, 189, 248),
            ide_gold: Color32::from_rgb(245, 190, 66),
            studio_neon: Color32::from_rgb(217, 119, 6),

            cosmic_navbar_glow: true,
            navbar_active_glow: Color32::from_rgb(245, 158, 11),
            dock_bg: Color32::from_rgb(12, 11, 15),
            dock_accent: Color32::from_rgb(212, 175, 55),

            override_page_colours: false,
            page_bg: Color32::from_rgb(10, 10, 13),
            page_surface: Color32::from_rgba_unmultiplied(22, 20, 26, 232),
            page_text: Color32::from_rgb(245, 240, 230),
            page_accent: Color32::from_rgb(212, 175, 55),

            custom_home_url: "space://home.space".to_string(),
            use_custom_spacepages: false,
            custom_spacepages_url: "space://conservatory.space".to_string(),
        }
    }

    pub fn preset_cyber_cyan() -> Self {
        Self {
            preset_name: "Cyber Cyan & Deep Slate".to_string(),
            header_bg_start: Color32::from_rgb(6, 14, 24),
            header_nebula_violet: Color32::from_rgb(12, 58, 82),
            header_nebula_cyan: Color32::from_rgb(8, 74, 94),
            header_bottom_border: Color32::from_rgb(34, 211, 238),
            show_nebula: true,
            show_starfield: true,
            header_bg_image_path: None,
            header_bg_image_dim: 0.32,
            apply_bg_image_to_navbar: false,
            glow_intensity: 0.80,

            pill_bg: Color32::from_rgba_unmultiplied(9, 22, 36, 228),
            pill_text: Color32::from_rgb(224, 247, 250),
            nav_icon_border: Color32::from_rgb(56, 112, 138),
            cyan_neon: Color32::from_rgb(34, 211, 238),
            violet_neon: Color32::from_rgb(56, 189, 248),
            fav_pill_neon: Color32::from_rgb(45, 212, 191),

            address_bg: Color32::from_rgb(4, 12, 20),
            address_border: Color32::from_rgb(34, 211, 238),
            address_text: Color32::from_rgb(207, 250, 254),
            go_fill: Color32::from_rgb(14, 116, 144),
            go_border: Color32::from_rgb(103, 232, 249),
            go_text: Color32::from_rgb(236, 254, 255),

            sql_neon: Color32::from_rgb(45, 212, 191),
            ide_gold: Color32::from_rgb(250, 204, 21),
            studio_neon: Color32::from_rgb(56, 189, 248),

            cosmic_navbar_glow: true,
            navbar_active_glow: Color32::from_rgb(45, 212, 191),
            dock_bg: Color32::from_rgb(6, 14, 24),
            dock_accent: Color32::from_rgb(34, 211, 238),

            override_page_colours: false,
            page_bg: Color32::from_rgb(6, 13, 22),
            page_surface: Color32::from_rgba_unmultiplied(12, 26, 42, 228),
            page_text: Color32::from_rgb(226, 248, 252),
            page_accent: Color32::from_rgb(34, 211, 238),

            custom_home_url: "space://home.space".to_string(),
            use_custom_spacepages: false,
            custom_spacepages_url: "space://conservatory.space".to_string(),
        }
    }

    pub fn preset_rose_nebula() -> Self {
        Self {
            preset_name: "Rose Nebula & Amethyst".to_string(),
            header_bg_start: Color32::from_rgb(16, 8, 24),
            header_nebula_violet: Color32::from_rgb(88, 24, 82),
            header_nebula_cyan: Color32::from_rgb(46, 16, 78),
            header_bottom_border: Color32::from_rgb(244, 114, 182),
            show_nebula: true,
            show_starfield: true,
            header_bg_image_path: None,
            header_bg_image_dim: 0.32,
            apply_bg_image_to_navbar: false,
            glow_intensity: 0.88,

            pill_bg: Color32::from_rgba_unmultiplied(24, 12, 34, 224),
            pill_text: Color32::from_rgb(253, 242, 248),
            nav_icon_border: Color32::from_rgb(126, 74, 132),
            cyan_neon: Color32::from_rgb(244, 114, 182),
            violet_neon: Color32::from_rgb(192, 132, 252),
            fav_pill_neon: Color32::from_rgb(232, 121, 249),

            address_bg: Color32::from_rgb(14, 6, 20),
            address_border: Color32::from_rgb(244, 114, 182),
            address_text: Color32::from_rgb(252, 231, 243),
            go_fill: Color32::from_rgb(190, 24, 93),
            go_border: Color32::from_rgb(251, 113, 133),
            go_text: Color32::from_rgb(255, 241, 242),

            sql_neon: Color32::from_rgb(56, 189, 248),
            ide_gold: Color32::from_rgb(251, 191, 36),
            studio_neon: Color32::from_rgb(232, 121, 249),

            cosmic_navbar_glow: true,
            navbar_active_glow: Color32::from_rgb(251, 113, 133),
            dock_bg: Color32::from_rgb(16, 8, 24),
            dock_accent: Color32::from_rgb(244, 114, 182),

            override_page_colours: false,
            page_bg: Color32::from_rgb(14, 7, 22),
            page_surface: Color32::from_rgba_unmultiplied(28, 14, 42, 228),
            page_text: Color32::from_rgb(253, 242, 248),
            page_accent: Color32::from_rgb(244, 114, 182),

            custom_home_url: "space://home.space".to_string(),
            use_custom_spacepages: false,
            custom_spacepages_url: "space://conservatory.space".to_string(),
        }
    }

    pub fn preset_daylight_studio() -> Self {
        Self {
            preset_name: "Daylight Pearl Studio".to_string(),
            header_bg_start: Color32::from_rgb(238, 242, 249),
            header_nebula_violet: Color32::from_rgb(219, 228, 252),
            header_nebula_cyan: Color32::from_rgb(212, 238, 248),
            header_bottom_border: Color32::from_rgb(14, 116, 144),
            show_nebula: true,
            show_starfield: false,
            header_bg_image_path: None,
            header_bg_image_dim: 0.18,
            apply_bg_image_to_navbar: false,
            glow_intensity: 0.45,

            pill_bg: Color32::from_rgba_unmultiplied(255, 255, 255, 242),
            pill_text: Color32::from_rgb(15, 23, 42),
            nav_icon_border: Color32::from_rgb(148, 163, 184),
            cyan_neon: Color32::from_rgb(2, 132, 199),
            violet_neon: Color32::from_rgb(124, 58, 237),
            fav_pill_neon: Color32::from_rgb(99, 102, 241),

            address_bg: Color32::from_rgb(255, 255, 255),
            address_border: Color32::from_rgb(2, 132, 199),
            address_text: Color32::from_rgb(15, 23, 42),
            go_fill: Color32::from_rgb(217, 119, 6),
            go_border: Color32::from_rgb(180, 83, 9),
            go_text: Color32::from_rgb(255, 255, 255),

            sql_neon: Color32::from_rgb(14, 116, 144),
            ide_gold: Color32::from_rgb(180, 83, 9),
            studio_neon: Color32::from_rgb(109, 40, 217),

            cosmic_navbar_glow: false,
            navbar_active_glow: Color32::from_rgb(225, 29, 72),
            dock_bg: Color32::from_rgb(232, 238, 246),
            dock_accent: Color32::from_rgb(2, 132, 199),

            override_page_colours: false,
            page_bg: Color32::from_rgb(248, 250, 252),
            page_surface: Color32::from_rgba_unmultiplied(255, 255, 255, 245),
            page_text: Color32::from_rgb(15, 23, 42),
            page_accent: Color32::from_rgb(2, 132, 199),

            custom_home_url: "space://home.space".to_string(),
            use_custom_spacepages: false,
            custom_spacepages_url: "space://conservatory.space".to_string(),
        }
    }

    pub fn all_presets() -> Vec<Self> {
        vec![
            Self::preset_internet2_cosmic(),
            Self::preset_conservatory_gold(),
            Self::preset_cyber_cyan(),
            Self::preset_rose_nebula(),
            Self::preset_daylight_studio(),
        ]
    }

    pub fn is_chrome_dark(&self) -> bool {
        let lum = (self.header_bg_start.r() as u32 * 299
            + self.header_bg_start.g() as u32 * 587
            + self.header_bg_start.b() as u32 * 114)
            / 1000;
        lum < 155
    }

    pub fn default_config_path() -> Option<PathBuf> {
        let home = std::env::var_os("HOME")
            .or_else(|| std::env::var_os("USERPROFILE"))
            .map(PathBuf::from)?;
        Some(home.join(".space_browser").join("chrome_style.json"))
    }

    pub fn save_to_default_disk(&self) -> Result<PathBuf, String> {
        let path = Self::default_config_path()
            .ok_or_else(|| "Could not resolve home directory".to_string())?;
        self.save_to_path(&path)?;
        Ok(path)
    }

    pub fn load_from_default_disk() -> Option<Self> {
        let path = Self::default_config_path()?;
        if !path.is_file() {
            return None;
        }
        let raw = std::fs::read_to_string(&path).ok()?;
        Self::from_json(&raw).ok()
    }

    pub fn save_to_path(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("Could not create folder {}: {}", parent.display(), e))?;
        }
        std::fs::write(path, self.to_json_pretty())
            .map_err(|e| format!("Failed writing {}: {}", path.display(), e))
    }

    pub fn color_to_hex(c: Color32) -> String {
        if c.a() == 255 {
            format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b())
        } else {
            format!("#{:02x}{:02x}{:02x}{:02x}", c.r(), c.g(), c.b(), c.a())
        }
    }

    pub fn hex_to_color(raw: &str) -> Option<Color32> {
        let h = raw.trim().trim_matches('"').trim_start_matches('#');
        match h.len() {
            6 => {
                let r = u8::from_str_radix(&h[0..2], 16).ok()?;
                let g = u8::from_str_radix(&h[2..4], 16).ok()?;
                let b = u8::from_str_radix(&h[4..6], 16).ok()?;
                Some(Color32::from_rgb(r, g, b))
            }
            8 => {
                let r = u8::from_str_radix(&h[0..2], 16).ok()?;
                let g = u8::from_str_radix(&h[2..4], 16).ok()?;
                let b = u8::from_str_radix(&h[4..6], 16).ok()?;
                let a = u8::from_str_radix(&h[6..8], 16).ok()?;
                Some(Color32::from_rgba_unmultiplied(r, g, b, a))
            }
            _ => None,
        }
    }

    pub fn to_json_pretty(&self) -> String {
        let esc = self.preset_name.replace('\\', "\\\\").replace('"', "\\\"");
        let bg_img_escaped = self
            .header_bg_image_path
            .as_deref()
            .unwrap_or("")
            .replace('\\', "\\\\")
            .replace('"', "\\\"");
        let home_escaped = self
            .custom_home_url
            .replace('\\', "\\\\")
            .replace('"', "\\\"");
        let spacepages_escaped = self
            .custom_spacepages_url
            .replace('\\', "\\\\")
            .replace('"', "\\\"");
        format!(
            concat!(
                "{{\n",
                "  \"preset_name\": \"{}\",\n",
                "  \"header_bg_start\": \"{}\",\n",
                "  \"header_nebula_violet\": \"{}\",\n",
                "  \"header_nebula_cyan\": \"{}\",\n",
                "  \"header_bottom_border\": \"{}\",\n",
                "  \"show_nebula\": {},\n",
                "  \"show_starfield\": {},\n",
                "  \"header_bg_image_path\": \"{}\",\n",
                "  \"header_bg_image_dim\": {:.3},\n",
                "  \"apply_bg_image_to_navbar\": {},\n",
                "  \"glow_intensity\": {:.3},\n",
                "  \"pill_bg\": \"{}\",\n",
                "  \"pill_text\": \"{}\",\n",
                "  \"nav_icon_border\": \"{}\",\n",
                "  \"cyan_neon\": \"{}\",\n",
                "  \"violet_neon\": \"{}\",\n",
                "  \"fav_pill_neon\": \"{}\",\n",
                "  \"address_bg\": \"{}\",\n",
                "  \"address_border\": \"{}\",\n",
                "  \"address_text\": \"{}\",\n",
                "  \"go_fill\": \"{}\",\n",
                "  \"go_border\": \"{}\",\n",
                "  \"go_text\": \"{}\",\n",
                "  \"sql_neon\": \"{}\",\n",
                "  \"ide_gold\": \"{}\",\n",
                "  \"studio_neon\": \"{}\",\n",
                "  \"cosmic_navbar_glow\": {},\n",
                "  \"navbar_active_glow\": \"{}\",\n",
                "  \"dock_bg\": \"{}\",\n",
                "  \"dock_accent\": \"{}\",\n",
                "  \"override_page_colours\": {},\n",
                "  \"page_bg\": \"{}\",\n",
                "  \"page_surface\": \"{}\",\n",
                "  \"page_text\": \"{}\",\n",
                "  \"page_accent\": \"{}\",\n",
                "  \"custom_home_url\": \"{}\",\n",
                "  \"use_custom_spacepages\": {},\n",
                "  \"custom_spacepages_url\": \"{}\"\n",
                "}}\n"
            ),
            esc,
            Self::color_to_hex(self.header_bg_start),
            Self::color_to_hex(self.header_nebula_violet),
            Self::color_to_hex(self.header_nebula_cyan),
            Self::color_to_hex(self.header_bottom_border),
            self.show_nebula,
            self.show_starfield,
            bg_img_escaped,
            self.header_bg_image_dim,
            self.apply_bg_image_to_navbar,
            self.glow_intensity,
            Self::color_to_hex(self.pill_bg),
            Self::color_to_hex(self.pill_text),
            Self::color_to_hex(self.nav_icon_border),
            Self::color_to_hex(self.cyan_neon),
            Self::color_to_hex(self.violet_neon),
            Self::color_to_hex(self.fav_pill_neon),
            Self::color_to_hex(self.address_bg),
            Self::color_to_hex(self.address_border),
            Self::color_to_hex(self.address_text),
            Self::color_to_hex(self.go_fill),
            Self::color_to_hex(self.go_border),
            Self::color_to_hex(self.go_text),
            Self::color_to_hex(self.sql_neon),
            Self::color_to_hex(self.ide_gold),
            Self::color_to_hex(self.studio_neon),
            self.cosmic_navbar_glow,
            Self::color_to_hex(self.navbar_active_glow),
            Self::color_to_hex(self.dock_bg),
            Self::color_to_hex(self.dock_accent),
            self.override_page_colours,
            Self::color_to_hex(self.page_bg),
            Self::color_to_hex(self.page_surface),
            Self::color_to_hex(self.page_text),
            Self::color_to_hex(self.page_accent),
            home_escaped,
            self.use_custom_spacepages,
            spacepages_escaped,
        )
    }

    pub fn from_json(raw: &str) -> Result<Self, String> {
        let trimmed = raw.trim();
        if !trimmed.contains('{') || !trimmed.contains(':') {
            return Err("Invalid colour theme JSON".to_string());
        }
        let mut out = Self::default();
        let mut matched_any = false;

        for line in trimmed.lines() {
            let clean = line.trim().trim_matches('{').trim_matches('}').trim_end_matches(',');
            let Some((k_raw, v_raw)) = clean.split_once(':') else {
                continue;
            };
            let key = k_raw.trim().trim_matches('"');
            let val = v_raw.trim();
            let val_unquoted = val.trim_matches('"').replace("\\\"", "\"").replace("\\\\", "\\");

            match key {
                "preset_name" => {
                    out.preset_name = val_unquoted;
                    matched_any = true;
                }
                "header_bg_start" => {
                    if let Some(c) = Self::hex_to_color(&val_unquoted) {
                        out.header_bg_start = c;
                        matched_any = true;
                    }
                }
                "header_nebula_violet" => {
                    if let Some(c) = Self::hex_to_color(&val_unquoted) {
                        out.header_nebula_violet = c;
                        matched_any = true;
                    }
                }
                "header_nebula_cyan" => {
                    if let Some(c) = Self::hex_to_color(&val_unquoted) {
                        out.header_nebula_cyan = c;
                        matched_any = true;
                    }
                }
                "header_bottom_border" => {
                    if let Some(c) = Self::hex_to_color(&val_unquoted) {
                        out.header_bottom_border = c;
                        matched_any = true;
                    }
                }
                "show_nebula" => {
                    out.show_nebula = val_unquoted.eq_ignore_ascii_case("true");
                    matched_any = true;
                }
                "show_starfield" => {
                    out.show_starfield = val_unquoted.eq_ignore_ascii_case("true");
                    matched_any = true;
                }
                "header_bg_image_path" => {
                    let trimmed_img = val_unquoted.trim();
                    if trimmed_img.is_empty() || trimmed_img.eq_ignore_ascii_case("null") {
                        out.header_bg_image_path = None;
                    } else {
                        out.header_bg_image_path = Some(trimmed_img.to_string());
                    }
                    matched_any = true;
                }
                "header_bg_image_dim" => {
                    if let Ok(f) = val_unquoted.parse::<f32>() {
                        out.header_bg_image_dim = f.clamp(0.0, 0.92);
                        matched_any = true;
                    }
                }
                "apply_bg_image_to_navbar" => {
                    out.apply_bg_image_to_navbar = val_unquoted.eq_ignore_ascii_case("true");
                    matched_any = true;
                }
                "glow_intensity" => {
                    if let Ok(f) = val_unquoted.parse::<f32>() {
                        out.glow_intensity = f.clamp(0.0, 1.5);
                        matched_any = true;
                    }
                }
                "pill_bg" => {
                    if let Some(c) = Self::hex_to_color(&val_unquoted) {
                        out.pill_bg = c;
                        matched_any = true;
                    }
                }
                "pill_text" => {
                    if let Some(c) = Self::hex_to_color(&val_unquoted) {
                        out.pill_text = c;
                        matched_any = true;
                    }
                }
                "nav_icon_border" => {
                    if let Some(c) = Self::hex_to_color(&val_unquoted) {
                        out.nav_icon_border = c;
                        matched_any = true;
                    }
                }
                "cyan_neon" => {
                    if let Some(c) = Self::hex_to_color(&val_unquoted) {
                        out.cyan_neon = c;
                        matched_any = true;
                    }
                }
                "violet_neon" => {
                    if let Some(c) = Self::hex_to_color(&val_unquoted) {
                        out.violet_neon = c;
                        matched_any = true;
                    }
                }
                "fav_pill_neon" => {
                    if let Some(c) = Self::hex_to_color(&val_unquoted) {
                        out.fav_pill_neon = c;
                        matched_any = true;
                    }
                }
                "address_bg" => {
                    if let Some(c) = Self::hex_to_color(&val_unquoted) {
                        out.address_bg = c;
                        matched_any = true;
                    }
                }
                "address_border" => {
                    if let Some(c) = Self::hex_to_color(&val_unquoted) {
                        out.address_border = c;
                        matched_any = true;
                    }
                }
                "address_text" => {
                    if let Some(c) = Self::hex_to_color(&val_unquoted) {
                        out.address_text = c;
                        matched_any = true;
                    }
                }
                "go_fill" => {
                    if let Some(c) = Self::hex_to_color(&val_unquoted) {
                        out.go_fill = c;
                        matched_any = true;
                    }
                }
                "go_border" => {
                    if let Some(c) = Self::hex_to_color(&val_unquoted) {
                        out.go_border = c;
                        matched_any = true;
                    }
                }
                "go_text" => {
                    if let Some(c) = Self::hex_to_color(&val_unquoted) {
                        out.go_text = c;
                        matched_any = true;
                    }
                }
                "sql_neon" => {
                    if let Some(c) = Self::hex_to_color(&val_unquoted) {
                        out.sql_neon = c;
                        matched_any = true;
                    }
                }
                "ide_gold" => {
                    if let Some(c) = Self::hex_to_color(&val_unquoted) {
                        out.ide_gold = c;
                        matched_any = true;
                    }
                }
                "studio_neon" => {
                    if let Some(c) = Self::hex_to_color(&val_unquoted) {
                        out.studio_neon = c;
                        matched_any = true;
                    }
                }
                "cosmic_navbar_glow" => {
                    out.cosmic_navbar_glow = val_unquoted.eq_ignore_ascii_case("true");
                    matched_any = true;
                }
                "navbar_active_glow" => {
                    if let Some(c) = Self::hex_to_color(&val_unquoted) {
                        out.navbar_active_glow = c;
                        matched_any = true;
                    }
                }
                "dock_bg" => {
                    if let Some(c) = Self::hex_to_color(&val_unquoted) {
                        out.dock_bg = c;
                        matched_any = true;
                    }
                }
                "dock_accent" => {
                    if let Some(c) = Self::hex_to_color(&val_unquoted) {
                        out.dock_accent = c;
                        matched_any = true;
                    }
                }
                "override_page_colours" => {
                    out.override_page_colours = val_unquoted.eq_ignore_ascii_case("true");
                    matched_any = true;
                }
                "page_bg" => {
                    if let Some(c) = Self::hex_to_color(&val_unquoted) {
                        out.page_bg = c;
                        matched_any = true;
                    }
                }
                "page_surface" => {
                    if let Some(c) = Self::hex_to_color(&val_unquoted) {
                        out.page_surface = c;
                        matched_any = true;
                    }
                }
                "page_text" => {
                    if let Some(c) = Self::hex_to_color(&val_unquoted) {
                        out.page_text = c;
                        matched_any = true;
                    }
                }
                "page_accent" => {
                    if let Some(c) = Self::hex_to_color(&val_unquoted) {
                        out.page_accent = c;
                        matched_any = true;
                    }
                }
                "custom_home_url" => {
                    let t = val_unquoted.trim();
                    if !t.is_empty() {
                        out.custom_home_url = t.to_string();
                    }
                    matched_any = true;
                }
                "use_custom_spacepages" => {
                    out.use_custom_spacepages = val_unquoted.eq_ignore_ascii_case("true");
                    matched_any = true;
                }
                "custom_spacepages_url" => {
                    let t = val_unquoted.trim();
                    if !t.is_empty() {
                        out.custom_spacepages_url = t.to_string();
                    }
                    matched_any = true;
                }
                _ => {}
            }
        }

        if !matched_any {
            return Err("No valid chrome colour keys found in JSON".to_string());
        }
        Ok(out)
    }
}

/// Builds a self-contained `egui::Shape::Vec` for the cosmic nebula + starlight backdrop (or a
/// user-chosen custom background picture with aspect-preserving cover cropping) inside `rect`.
pub fn build_cosmic_backdrop_shape_with_texture(
    rect: Rect,
    rounding: f32,
    style: &BrowserChromeStyle,
    custom_tex: Option<(egui::TextureId, Vec2)>,
    draw_bottom_line: bool,
) -> egui::Shape {
    if rect.width() <= 2.0_f32 || rect.height() <= 2.0_f32 {
        return egui::Shape::Noop;
    }
    let mut shapes: Vec<egui::Shape> = Vec::with_capacity(96);

    if let Some((tex_id, tex_size)) = custom_tex {
        // Aspect-ratio-preserving `cover` UV crop so any portrait, landscape, or wide banner photo looks crisp!
        let bar_aspect = (rect.width() / rect.height().max(1.0_f32)).max(0.01_f32);
        let img_aspect = if tex_size.x > 1.0_f32 && tex_size.y > 1.0_f32 {
            tex_size.x / tex_size.y
        } else {
            bar_aspect
        };
        let uv_rect = if img_aspect > bar_aspect {
            let u_span = (bar_aspect / img_aspect).clamp(0.05_f32, 1.0_f32);
            let u0 = (1.0_f32 - u_span) * 0.5_f32;
            Rect::from_min_max(Pos2::new(u0, 0.0_f32), Pos2::new(u0 + u_span, 1.0_f32))
        } else {
            let v_span = (img_aspect / bar_aspect).clamp(0.05_f32, 1.0_f32);
            let v0 = (1.0_f32 - v_span) * 0.5_f32;
            Rect::from_min_max(Pos2::new(0.0_f32, v0), Pos2::new(1.0_f32, v0 + v_span))
        };

        shapes.push(egui::Shape::image(tex_id, rect, uv_rect, Color32::WHITE));
        let dim_alpha = (style.header_bg_image_dim.clamp(0.0_f32, 0.92_f32) * 255.0_f32) as u8;
        if dim_alpha > 2 {
            shapes.push(egui::Shape::rect_filled(
                rect,
                Rounding::same(rounding),
                Color32::from_black_alpha(dim_alpha),
            ));
        }
    } else if style.show_nebula && rounding <= 0.5_f32 {
        // Continuous GPU-shaded cosmic nebula mesh across the header bar
        let cols = 24usize;
        let rows = 5usize;
        let mut mesh = egui::epaint::Mesh::default();
        let clouds: &[(f32, f32, f32, f32, Color32, f32)] = &[
            (0.14, 0.35, 0.19, 0.85, style.header_nebula_violet, 0.72),
            (0.40, 0.25, 0.24, 0.90, style.header_nebula_cyan, 0.85),
            (0.64, 0.55, 0.22, 0.92, style.header_nebula_violet, 0.92),
            (0.84, 0.32, 0.16, 0.80, style.header_nebula_cyan, 0.68),
            (0.27, 0.82, 0.16, 0.75, style.header_nebula_violet, 0.55),
        ];

        for ry in 0..=rows {
            let fy = ry as f32 / rows as f32;
            let y = rect.top() + fy * rect.height();
            for cx in 0..=cols {
                let fx = cx as f32 / cols as f32;
                let x = rect.left() + fx * rect.width();

                let mut r = style.header_bg_start.r() as f32;
                let mut g = style.header_bg_start.g() as f32;
                let mut b = style.header_bg_start.b() as f32;

                for &(ux, uy, sx, sy, col, weight) in clouds {
                    let dx = (fx - ux) / sx;
                    let dy = (fy - uy) / sy;
                    let d2 = dx * dx + dy * dy;
                    if d2 < 3.2_f32 {
                        let falloff = (-d2).exp() * weight;
                        r = r * (1.0_f32 - falloff * 0.55_f32) + col.r() as f32 * falloff * 0.85_f32;
                        g = g * (1.0_f32 - falloff * 0.55_f32) + col.g() as f32 * falloff * 0.85_f32;
                        b = b * (1.0_f32 - falloff * 0.55_f32) + col.b() as f32 * falloff * 0.85_f32;
                    }
                }

                mesh.colored_vertex(
                    Pos2::new(x, y),
                    Color32::from_rgb(
                        r.clamp(0.0_f32, 255.0_f32) as u8,
                        g.clamp(0.0_f32, 255.0_f32) as u8,
                        b.clamp(0.0_f32, 255.0_f32) as u8,
                    ),
                );
            }
        }

        let stride = (cols + 1) as u32;
        for ry in 0..rows as u32 {
            for cx in 0..cols as u32 {
                let i0 = ry * stride + cx;
                let i1 = i0 + 1;
                let i2 = i0 + stride;
                let i3 = i2 + 1;
                mesh.add_triangle(i0, i2, i1);
                mesh.add_triangle(i1, i2, i3);
            }
        }
        shapes.push(egui::Shape::mesh(mesh));
    } else {
        shapes.push(egui::Shape::rect_filled(
            rect,
            Rounding::same(rounding),
            style.header_bg_start,
        ));
        if style.show_nebula {
            let w = rect.width();
            let h = rect.height();
            for &(fx, fy, col, alpha) in &[
                (0.22_f32, 0.45_f32, style.header_nebula_cyan, 42_u8),
                (0.68_f32, 0.52_f32, style.header_nebula_violet, 48_u8),
            ] {
                let rad = (h * 0.44_f32).max(6.0_f32);
                shapes.push(egui::Shape::circle_filled(
                    Pos2::new(rect.left() + w * fx, rect.top() + h * fy),
                    rad,
                    Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), alpha),
                ));
            }
        }
    }

    if style.show_starfield {
        let inner = rect.shrink(3.0);
        let w = inner.width().max(1.0);
        let h = inner.height().max(1.0);
        let star_count = ((w * 0.085) as usize).clamp(32, 128);
        for i in 0..star_count {
            let h1 = ((i as u32).wrapping_mul(2654435761)) ^ 0x9E3779B9;
            let h2 = ((i as u32).wrapping_mul(2246822519)).rotate_left(13);
            let fx = ((h1 & 0xFFFF) as f32) / 65535.0;
            let fy = (((h1 >> 16) & 0xFFFF) as f32) / 65535.0;
            let pos = Pos2::new(inner.left() + fx * w, inner.top() + fy * h);
            let radius = 0.55 + ((h2 & 0xFF) as f32 / 255.0) * 0.85;
            let alpha = 95 + (((h2 >> 8) & 0x7F) as u8);
            let tint = if i % 5 == 0 {
                Color32::from_rgba_unmultiplied(186, 230, 253, alpha)
            } else if i % 7 == 0 {
                Color32::from_rgba_unmultiplied(233, 213, 255, alpha)
            } else {
                Color32::from_rgba_unmultiplied(248, 250, 252, alpha)
            };
            shapes.push(egui::Shape::circle_filled(pos, radius, tint));

            if i % 19 == 3 && pos.y - 6.0_f32 > rect.top() && pos.y + 6.0_f32 < rect.bottom() {
                let arm = 4.2_f32 + (i % 4) as f32 * 1.2_f32;
                let glint_col = Color32::from_rgba_unmultiplied(224, 242, 254, 150);
                shapes.push(egui::Shape::line_segment(
                    [Pos2::new(pos.x - arm, pos.y), Pos2::new(pos.x + arm, pos.y)],
                    Stroke::new(0.8_f32, glint_col),
                ));
                shapes.push(egui::Shape::line_segment(
                    [Pos2::new(pos.x, pos.y - arm), Pos2::new(pos.x, pos.y + arm)],
                    Stroke::new(0.8_f32, glint_col),
                ));
                shapes.push(egui::Shape::circle_filled(pos, 1.4_f32, Color32::WHITE));
            }
        }
    }

    if draw_bottom_line {
        let glow_a = (95.0_f32 * style.glow_intensity).clamp(0.0_f32, 220.0_f32) as u8;
        let line_y = rect.bottom() - 0.5_f32;
        if glow_a > 6 {
            shapes.push(egui::Shape::line_segment(
                [
                    Pos2::new(rect.left(), line_y - 1.0_f32),
                    Pos2::new(rect.right(), line_y - 1.0_f32),
                ],
                Stroke::new(
                    2.6_f32,
                    Color32::from_rgba_unmultiplied(
                        style.header_bottom_border.r(),
                        style.header_bottom_border.g(),
                        style.header_bottom_border.b(),
                        glow_a / 2,
                    ),
                ),
            ));
        }
        shapes.push(egui::Shape::line_segment(
            [Pos2::new(rect.left(), line_y), Pos2::new(rect.right(), line_y)],
            Stroke::new(
                1.0_f32,
                Color32::from_rgba_unmultiplied(
                    style.header_bottom_border.r(),
                    style.header_bottom_border.g(),
                    style.header_bottom_border.b(),
                    155_u8.max(glow_a),
                ),
            ),
        ));
    }

    egui::Shape::Vec(shapes)
}

/// Builds a self-contained `egui::Shape::Vec` for the cosmic nebula + starlight backdrop inside `rect`.
pub fn build_cosmic_backdrop_shape(
    rect: Rect,
    rounding: f32,
    style: &BrowserChromeStyle,
    draw_bottom_line: bool,
) -> egui::Shape {
    build_cosmic_backdrop_shape_with_texture(rect, rounding, style, None, draw_bottom_line)
}

/// Paints the cosmic nebula + starlight glints backdrop across `rect` (used for the top Menu Bar
/// and optionally for cosmic `navbar` banners).
pub fn paint_cosmic_backdrop(
    painter: &Painter,
    rect: Rect,
    style: &BrowserChromeStyle,
    draw_bottom_line: bool,
) {
    let shape = build_cosmic_backdrop_shape(rect, 0.0_f32, style, draw_bottom_line);
    painter.with_clip_rect(rect).add(shape);
}

/// Paints a multi-layered neon outer glow + crisp inner neon stroke around any widget `rect`.
pub fn paint_neon_halo(
    painter: &Painter,
    rect: Rect,
    rounding: f32,
    neon: Color32,
    glow_intensity: f32,
    hovered: bool,
) {
    let boost = if hovered { 1.32_f32 } else { 1.0_f32 };
    let intensity = (glow_intensity * boost).clamp(0.0_f32, 1.6_f32);

    if intensity > 0.05_f32 {
        let outer_a = (26.0_f32 * intensity).clamp(0.0_f32, 95.0_f32) as u8;
        let mid_a = (54.0_f32 * intensity).clamp(0.0_f32, 145.0_f32) as u8;
        painter.rect_stroke(
            rect.expand(2.6_f32),
            Rounding::same(rounding + 2.6_f32),
            Stroke::new(
                2.2_f32,
                Color32::from_rgba_unmultiplied(neon.r(), neon.g(), neon.b(), outer_a),
            ),
        );
        painter.rect_stroke(
            rect.expand(1.1_f32),
            Rounding::same(rounding + 1.1_f32),
            Stroke::new(
                1.5_f32,
                Color32::from_rgba_unmultiplied(neon.r(), neon.g(), neon.b(), mid_a),
            ),
        );
    }

    let core_a = if hovered { 255 } else { 218 };
    let core_col = if hovered {
        Color32::from_rgba_unmultiplied(
            neon.r().saturating_add(24),
            neon.g().saturating_add(24),
            neon.b().saturating_add(24),
            core_a,
        )
    } else {
        Color32::from_rgba_unmultiplied(neon.r(), neon.g(), neon.b(), core_a)
    };
    painter.rect_stroke(
        rect,
        Rounding::same(rounding),
        Stroke::new(if hovered { 1.45_f32 } else { 1.15_f32 }, core_col),
    );
}

/// Paints the signature Internet 2 dual cyan-left -> violet/magenta-right glowing border on `navbar`.
pub fn paint_dual_cosmic_frame(
    painter: &Painter,
    rect: Rect,
    rounding: f32,
    left_neon: Color32,
    right_neon: Color32,
    glow_intensity: f32,
) {
    let mid_x = rect.center().x;
    let left_clip = Rect::from_min_max(
        Pos2::new(rect.left() - 6.0, rect.top() - 6.0),
        Pos2::new(mid_x + 2.0, rect.bottom() + 6.0),
    );
    let right_clip = Rect::from_min_max(
        Pos2::new(mid_x - 2.0, rect.top() - 6.0),
        Pos2::new(rect.right() + 6.0, rect.bottom() + 6.0),
    );
    paint_neon_halo(
        &painter.with_clip_rect(left_clip),
        rect,
        rounding,
        left_neon,
        glow_intensity,
        false,
    );
    paint_neon_halo(
        &painter.with_clip_rect(right_clip),
        rect,
        rounding,
        right_neon,
        glow_intensity,
        false,
    );
}

/// Renders a cosmic neon-bordered pill button WITHOUT using `ui.scope` (preserving layout flow).
#[allow(clippy::too_many_arguments)]
pub fn chrome_neon_pill(
    ui: &mut egui::Ui,
    label: impl Into<String>,
    text_color: Color32,
    fill_override: Option<Color32>,
    neon_border: Color32,
    style: &BrowserChromeStyle,
    enabled: bool,
    compact: bool,
    bold: bool,
) -> egui::Response {
    let text_str = label.into();
    let base_fill = fill_override.unwrap_or_else(|| {
        // Subtle 10% tint of the neon colour blended into `style.pill_bg`
        let r = ((style.pill_bg.r() as u32 * 88 + neon_border.r() as u32 * 12) / 100) as u8;
        let g = ((style.pill_bg.g() as u32 * 88 + neon_border.g() as u32 * 12) / 100) as u8;
        let b = ((style.pill_bg.b() as u32 * 88 + neon_border.b() as u32 * 12) / 100) as u8;
        Color32::from_rgba_unmultiplied(r, g, b, style.pill_bg.a())
    });
    let hov_fill = Color32::from_rgba_unmultiplied(
        base_fill.r().saturating_add(22),
        base_fill.g().saturating_add(22),
        base_fill.b().saturating_add(28),
        245,
    );
    let act_fill = Color32::from_rgba_unmultiplied(
        neon_border.r(),
        neon_border.g(),
        neon_border.b(),
        95,
    );

    let rounding = if compact { 6.0 } else { 7.0 };
    let old_widgets = ui.visuals().widgets.clone();
    let old_pad = ui.spacing().button_padding;
    {
        let w = &mut ui.visuals_mut().widgets;
        w.inactive.weak_bg_fill = base_fill;
        w.inactive.bg_fill = base_fill;
        w.inactive.bg_stroke = Stroke::NONE;
        w.inactive.rounding = Rounding::same(rounding);

        w.hovered.weak_bg_fill = hov_fill;
        w.hovered.bg_fill = hov_fill;
        w.hovered.bg_stroke = Stroke::NONE;
        w.hovered.rounding = Rounding::same(rounding);

        w.active.weak_bg_fill = act_fill;
        w.active.bg_fill = act_fill;
        w.active.bg_stroke = Stroke::NONE;
        w.active.rounding = Rounding::same(rounding);
    }
    ui.spacing_mut().button_padding = if compact {
        Vec2::new(7.5, 2.5)
    } else {
        Vec2::new(9.5, 4.0)
    };

    let mut rt = RichText::new(&text_str)
        .size(if compact { 11.5 } else { 12.2 })
        .color(if enabled {
            text_color
        } else {
            Color32::from_rgba_unmultiplied(text_color.r(), text_color.g(), text_color.b(), 110)
        });
    if bold {
        rt = rt.strong();
    }

    let resp = ui.add_enabled(enabled, egui::Button::new(rt));
    ui.visuals_mut().widgets = old_widgets;
    ui.spacing_mut().button_padding = old_pad;

    let glow_scale = if enabled {
        style.glow_intensity
    } else {
        style.glow_intensity * 0.25
    };
    paint_neon_halo(
        ui.painter(),
        resp.rect,
        rounding,
        neon_border,
        glow_scale,
        resp.hovered() && enabled,
    );
    resp
}

/// Interactive "Restyle & Edit Colours" floating studio window.
pub fn render_restyle_window(
    ctx: &egui::Context,
    open: &mut bool,
    style: &mut BrowserChromeStyle,
    dialog_busy: bool,
) -> RestyleAction {
    if !*open {
        return RestyleAction::None;
    }

    let mut action = RestyleAction::None;
    let before = style.clone();
    let mut keep_open = *open;

    egui::Window::new("🎨 Restyle & Edit Colours — Cosmic Chrome Studio")
        .open(&mut keep_open)
        .resizable(true)
        .default_width(560.0)
        .default_height(610.0)
        .show(ctx, |ui| {
            ui.label(
                RichText::new(
                    "Customize SpaceBrowser's Cosmic Neon Menu Bar, Pill Borders, Glow Intensity & Page Theme, or load/save JSON colour themes.",
                )
                .size(12.0)
                .color(Color32::from_rgb(148, 163, 184)),
            );
            ui.add_space(6.0);

            // Top Preset Strip
            ui.group(|ui| {
                ui.label(RichText::new("✨ Built-in Colour Presets").strong());
                ui.horizontal_wrapped(|ui| {
                    for preset in BrowserChromeStyle::all_presets() {
                        let is_cur = style.preset_name == preset.preset_name;
                        let lbl = if is_cur {
                            format!("✔ {}", preset.preset_name)
                        } else {
                            preset.preset_name.clone()
                        };
                        if ui.selectable_label(is_cur, lbl).clicked() {
                            let keep_override = style.override_page_colours;
                            *style = preset;
                            style.override_page_colours = keep_override;
                        }
                    }
                });
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add_enabled(
                            !dialog_busy,
                            egui::Button::new("📂 Load Colour Theme (.json)…"),
                        )
                        .clicked()
                    {
                        action = RestyleAction::RequestLoadJsonDialog;
                    }
                    if ui
                        .add_enabled(
                            !dialog_busy,
                            egui::Button::new("💾 Save Colour Theme As (.json)…"),
                        )
                        .clicked()
                    {
                        action = RestyleAction::RequestSaveJsonDialog;
                    }
                    if ui
                        .button("↺ Reset to Internet 2 Default")
                        .on_hover_text("Restore the default Internet 2 Cosmic Neon chrome")
                        .clicked()
                    {
                        *style = BrowserChromeStyle::preset_internet2_cosmic();
                    }
                });
            });

            ui.add_space(6.0);

            egui::ScrollArea::vertical()
                .max_height(430.0)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label("Theme Name:");
                        ui.text_edit_singleline(&mut style.preset_name);
                    });
                    ui.add_space(6.0);

                    // Section 1: Cosmic Backdrop, Starfield Off, or Custom Background Picture
                    egui::CollapsingHeader::new(
                        "🌌 1. Menu Bar Backdrop: Starfield, Solid Colour, or Custom Picture",
                    )
                    .default_open(true)
                    .show(ui, |ui| {
                        let has_custom_pic = style.header_bg_image_path.is_some();
                        let starfield_mode =
                            !has_custom_pic && (style.show_starfield || style.show_nebula);
                        let solid_off_mode =
                            !has_custom_pic && !style.show_starfield && !style.show_nebula;

                        ui.horizontal_wrapped(|ui| {
                            let is_default_space_banner = style
                                .header_bg_image_path
                                .as_deref()
                                .map(|p| p.ends_with("Space.jpeg"))
                                .unwrap_or(false)
                                && !style.show_starfield;
                            if ui
                                .selectable_label(
                                    is_default_space_banner,
                                    "🌌 Space.jpeg Banner (Default)",
                                )
                                .on_hover_text(
                                    "Use Space.jpeg in media/ as the main banner with starfield off",
                                )
                                .clicked()
                            {
                                style.header_bg_image_path = Some("media/Space.jpeg".to_string());
                                style.header_bg_image_dim = 0.22;
                                style.show_starfield = false;
                                style.show_nebula = false;
                            }
                            if ui
                                .selectable_label(starfield_mode, "✨ Cosmic Starfield & Nebula")
                                .on_hover_text("Enable cosmic starfield sparkles and nebula clouds")
                                .clicked()
                            {
                                style.header_bg_image_path = None;
                                style.show_starfield = true;
                                style.show_nebula = true;
                            }
                            if ui
                                .selectable_label(solid_off_mode, "⬛ Starfield Off (Solid Bar)")
                                .on_hover_text(
                                    "Turn menu starfield and nebula clouds off for a clean solid colour bar",
                                )
                                .clicked()
                            {
                                style.header_bg_image_path = None;
                                style.show_starfield = false;
                                style.show_nebula = false;
                            }
                            if ui
                                .add_enabled(
                                    !dialog_busy,
                                    egui::SelectableLabel::new(
                                        has_custom_pic && !is_default_space_banner,
                                        "🖼 Custom Picture of Your Choice…",
                                    ),
                                )
                                .on_hover_text(
                                    "Replace the menu bar banner with any PNG, JPG, WebP, GIF, BMP, or SVG image",
                                )
                                .clicked()
                            {
                                action = RestyleAction::RequestPickBgImageDialog;
                            }
                        });

                        ui.add_space(4.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.checkbox(&mut style.show_nebula, "Nebula Clouds");
                            ui.checkbox(&mut style.show_starfield, "Starfield & Sparkles");
                            ui.checkbox(&mut style.cosmic_navbar_glow, "Cosmic Page Navbar Glow");
                        });

                        if let Some(bg_path) = style.header_bg_image_path.clone() {
                            ui.add_space(4.0);
                            let short_name = Path::new(&bg_path)
                                .file_name()
                                .and_then(|n| n.to_str())
                                .unwrap_or(&bg_path);
                            ui.group(|ui| {
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(
                                        RichText::new(format!("🖼 Active Picture: {}", short_name))
                                            .color(Color32::from_rgb(125, 211, 252))
                                            .strong(),
                                    )
                                    .on_hover_text(&bg_path);
                                    if ui
                                        .add_enabled(
                                            !dialog_busy,
                                            egui::Button::new("📂 Change Picture…"),
                                        )
                                        .clicked()
                                    {
                                        action = RestyleAction::RequestPickBgImageDialog;
                                    }
                                    if ui.button("✖ Clear Picture").clicked() {
                                        style.header_bg_image_path = None;
                                    }
                                });
                                ui.horizontal(|ui| {
                                    ui.label("Picture Darkening Tint (Button Legibility):");
                                    ui.add(
                                        egui::Slider::new(
                                            &mut style.header_bg_image_dim,
                                            0.0..=0.88,
                                        )
                                        .show_value(true),
                                    );
                                });
                                ui.checkbox(
                                    &mut style.apply_bg_image_to_navbar,
                                    "Also apply custom picture to Cosmic Page Navbar banner",
                                );
                            });
                        }

                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.label("Neon Glow Intensity:");
                            ui.add(egui::Slider::new(&mut style.glow_intensity, 0.0..=1.4));
                        });
                        egui::Grid::new("restyle_grid_backdrop")
                            .num_columns(2)
                            .spacing([18.0, 6.0])
                            .show(ui, |ui| {
                                color_row(ui, "Deep Space / Solid Base", &mut style.header_bg_start);
                                color_row(
                                    ui,
                                    "Violet Nebula Cloud",
                                    &mut style.header_nebula_violet,
                                );
                                color_row(ui, "Cyan/Indigo Nebula", &mut style.header_nebula_cyan);
                                color_row(
                                    ui,
                                    "Header Bottom Glow Line",
                                    &mut style.header_bottom_border,
                                );
                            });
                    })
                    .header_response
                    .on_hover_text(
                        "Turn the menu starfield off, edit cosmic colours, or pick any picture of your choice",
                    );

                    ui.add_space(4.0);

                    // Section 2: Toolbar Pills & Address Bar
                    egui::CollapsingHeader::new("🎛 2. Menu Bar Neon Pills, Address Bar & Go Button")
                        .default_open(true)
                        .show(ui, |ui| {
                            egui::Grid::new("restyle_grid_pills")
                                .num_columns(2)
                                .spacing([18.0, 6.0])
                                .show(ui, |ui| {
                                    color_row(ui, "Pill Button Fill", &mut style.pill_bg);
                                    color_row(ui, "Pill Button Text", &mut style.pill_text);
                                    color_row(
                                        ui,
                                        "Cyan Neon (Menu & Home)",
                                        &mut style.cyan_neon,
                                    );
                                    color_row(
                                        ui,
                                        "Violet Neon (SpacePages/Open/Downloads)",
                                        &mut style.violet_neon,
                                    );
                                    color_row(
                                        ui,
                                        "Favorites Strip Pill Border",
                                        &mut style.fav_pill_neon,
                                    );
                                    color_row(
                                        ui,
                                        "Compact Icon Border (← → ⟳ ★ 🔍)",
                                        &mut style.nav_icon_border,
                                    );
                                    color_row(ui, "Address Bar Fill", &mut style.address_bg);
                                    color_row(
                                        ui,
                                        "Address Bar Neon Glow",
                                        &mut style.address_border,
                                    );
                                    color_row(ui, "Address Bar Text", &mut style.address_text);
                                    color_row(ui, "'Go' Button Fill", &mut style.go_fill);
                                    color_row(ui, "'Go' Button Glow", &mut style.go_border);
                                    color_row(ui, "'Go' Button Text", &mut style.go_text);
                                    color_row(ui, "'🗄 SQL' Neon Accent", &mut style.sql_neon);
                                    color_row(ui, "'⊞ IDE' Gold Accent", &mut style.ide_gold);
                                    color_row(
                                        ui,
                                        "'</> Studio' Neon Accent",
                                        &mut style.studio_neon,
                                    );
                                });
                        });

                    ui.add_space(4.0);

                    // Section 3: Navbar & Bottom Dock
                    ui.collapsing("🧭 3. Page Navbar Highlight & Bottom Audio Dock", |ui| {
                        egui::Grid::new("restyle_grid_dock")
                            .num_columns(2)
                            .spacing([18.0, 6.0])
                            .show(ui, |ui| {
                                color_row(
                                    ui,
                                    "Active Navbar Pill Glow (e.g. Coral/Rose)",
                                    &mut style.navbar_active_glow,
                                );
                                color_row(ui, "Bottom Audio Dock Fill", &mut style.dock_bg);
                                color_row(ui, "Bottom Audio Dock Accent", &mut style.dock_accent);
                            });
                    });

                    ui.add_space(4.0);

                    // Section 4: Optional Page @theme Override
                    ui.collapsing("📄 4. Page Content @theme Colour Override", |ui| {
                        ui.checkbox(
                            &mut style.override_page_colours,
                            "Override active page @theme colours with custom palette below",
                        );
                        egui::Grid::new("restyle_grid_page")
                            .num_columns(2)
                            .spacing([18.0, 6.0])
                            .show(ui, |ui| {
                                color_row(ui, "Page Background", &mut style.page_bg);
                                color_row(ui, "Card / Panel Surface", &mut style.page_surface);
                                color_row(ui, "Primary Page Text", &mut style.page_text);
                                color_row(ui, "Page Accent", &mut style.page_accent);
                            });
                        ui.add_space(4.0);
                        if ui
                            .button("✨ Stamp Page Colours into Current .space @theme Block")
                            .on_hover_text(
                                "Writes these 4 colours directly into the current page's @theme source",
                            )
                            .clicked()
                        {
                            action = RestyleAction::StampIntoPageSml;
                        }
                    });
                });
        });

    *open = keep_open;
    if action == RestyleAction::None && *style != before {
        action = RestyleAction::Changed;
    }
    action
}

fn color_row(ui: &mut egui::Ui, label: &str, color: &mut Color32) {
    ui.label(label);
    ui.horizontal(|ui| {
        ui.color_edit_button_srgba(color);
        ui.monospace(BrowserChromeStyle::color_to_hex(*color));
    });
    ui.end_row();
}
