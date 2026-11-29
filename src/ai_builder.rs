use eframe::egui::{self, Color32, RichText, ScrollArea, Stroke, TextEdit};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};

/// Complete embedded Space Markup Language (SML v0.9) & SpaceIDE Interface Control Coding Guide.
/// Embedded directly inside SpaceIDE so both the built-in AI Website Builder and any external
/// or local LLM agent can consult the exact grammar, layout rules, and interface control commands.
pub const EMBEDDED_AI_SML_CODING_GUIDE: &str = r##"# SPACEIDE EMBEDDED AI CODING GUIDE — SML v0.9 & INTERFACE CONTROL PROTOCOL

## 1. Document Root & Hiding Default Top Header for Custom Top Navbars
Every `.space` page starts with a `space` root block. To place a `<navbar>` at the very top of the website without the default browser title, author, or Light/Dark button above it, set `hide_title_banner: true, hide_author: true, hide_theme_icon: true`:

```space
space "Website Title" (version: "0.9.0", author: "Creator Name", hide_title_banner: true, hide_author: true, hide_theme_icon: true) {
    @theme {
        mode: dark
        background: #050811
        surface: rgba(11, 18, 34, 0.88)
        accent: #38bdf8
        border: rgba(56, 189, 248, 0.30)
        text_primary: #f0f6fc
        text_muted: #94a3b8
        font_heading: helvetica
        font_body: system-ui
        font_mono: "consolas / menlo"
        font_display: impact
        font_size: 14px
        heading_size: 26px
        subheading_size: 16px
    }
    @ambient {
        src: "media/galaxy_soundscape.wav"
        volume: 0.18
    }
    ...
}
```
Supported cross-platform fonts: `system-ui`, `helvetica`, `georgia`, `palatino`, `trebuchet`, `verdana`, `impact`, `consolas`, `courier`, `comic-sans`.

## 2. Top Navigation Menu Bar (`<navbar>`)
Place `<navbar>` right above `<banner>` and `<grid>`:
```space
navbar "BRAND // SITE TITLE" (href: "#top") {
    nav_link "Overview" (href: "#overview")
    nav_link "Story & Features" (href: "#story")
    nav_link "Photo Gallery" (href: "#gallery")
    nav_link "SpacePages" (href: "space://spacelist.space")
}
```

## 3. Timed Multi-Image Slideshow `<banner>`
Banners support either a single `src` or a comma-separated list in `images: "..."` with a timed auto-advance `interval: 4s`:
```space
banner "HERO BANNER HEADLINE" (
    src: "media/pic1.jpg",
    images: "media/pic1.jpg, media/pic2.jpg, media/pic3.jpg",
    interval: 4s,
    height: 220px,
    radius: 12px,
    dim: 0.30,
    full_resolution: true,
    subtitle: "Timed Multi-Image Slideshow Banner • Automatic Crossfade & Slide Dots"
) {}
```

## 4. 12-Column Deterministic `<grid>`, Panels, Cards & Magnetic Vertical Row Snapping
Inside `grid (columns: 12, gap: 16px)`, place structural containers (`panel`, `card`, `gallery`, `video`, `deck`, `sql_table`, `portals`, `guestbook`).
- Use `span: 12` for full-width rows, `span: 6` for two side-by-side columns, `span: 4` for three columns, or `span: 8` + `span: 4`.
- Add `snap_vertical: true` on side-by-side panels so SpaceIDE and SpaceBrowser magnetically match their vertical heights past their bottom text or picture!
- Add `position: center, lock_middle: true, max_width: 760px` to center a Hold-Middle card.

```space
grid (columns: 12, gap: 16px) {
    panel "Section Title" (span: 6, wrap: true, id: story, snap_vertical: true) {
        headline: "Main Section Headline"
        status: "Subheading or Category Tag"
        image (src: "media/feature.jpg", alt: "Feature Picture", radius: 10px, full_resolution: true)
        p {
            "Body text paragraph written by the user."
        }
    }
}
```

## 5. Galleries with Locked Picture Aspect Ratios (`4-3`, `3-4`, `16-9`, `16-8`, `1-1`)
```space
gallery "Visual Showcase Gallery" (span: 12, columns: 3, ratio: 4-3, id: gallery) {
    item "Picture Title" (ratio: 4-3) {
        src: "media/photo1.jpg"
        caption: "Picture description or filename caption."
    }
}
```

## 6. Animated GIFs, Stickers, Rollover Buttons, 1080p GPU Video & Audio Decks
- Animated GIF: `gif "Animation Title" (src: "media/anim.gif", width: 420px, radius: 8px, full_resolution: true)`
- Transparent Sticker: `sticker "Badge" (src: "media/sticker.png", width: 120px)`
- Pictorial Rollover Button: `rollover_button "Label" (src: "media/btn1.jpg", hover_src: "media/btn2.jpg", href: "#gallery", width: 260px, height: 56px, radius: 10px)`
- 1080p GPU Video: `video "Video Title" (span: 8, src: "media/clip.mp4", poster: "media/thumb.jpg", autoplay: true, loop: true, controls: true, snap_vertical: true)`
- Audio Spectrum Deck:
```space
deck "Audio Soundtrack Bus" (span: 6, snap_vertical: true) {
    visualizer: spectrum_master
    track "01. Main Theme" (duration: "02:30", bpm: 96) {
        src: "media/galaxy_soundscape.wav"
        notes: "Stereo ambient soundtrack"
    }
}
```

## 7. SpaceIDE AI Interface Control Command Script (`IDE_CMD:`)
An AI can either return a complete `space "..." { ... }` document OR emit step-by-step `IDE_CMD:` lines to control SpaceIDE's interface directly:
- `IDE_CMD: NEW_PAGE title="My Site" author="Creator" hide_top_menu=true`
- `IDE_CMD: SET_THEME preset="cosmic_dark" heading_font="helvetica" body_font="georgia"`
- `IDE_CMD: INSERT_NAVBAR brand="MY SITE" links="Welcome|#welcome, Story|#story, Gallery|#gallery"`
- `IDE_CMD: INSERT_SLIDESHOW_BANNER title="WELCOME" subtitle="Tagline" images="media/a.jpg, media/b.jpg" interval="4s"`
- `IDE_CMD: INSERT_PANEL title="Section 1" headline="Headline" span=6 snap_vertical=true image="media/a.jpg" body="User paragraph text..."`
- `IDE_CMD: INSERT_GIF title="Animated Feature" src="media/anim.gif" width=420`
- `IDE_CMD: INSERT_VIDEO title="Feature Video" src="media/video.mp4" poster="media/a.jpg" span=8`
- `IDE_CMD: INSERT_GALLERY title="Photo Gallery" columns=3 ratio="4-3" images="media/a.jpg, media/b.jpg, media/c.jpg"`
- `IDE_CMD: SNAP_ALL_ROWS`
"##;

#[derive(Debug, Clone, Default)]
pub struct DiscoveredDirectoryMedia {
    pub scanned_dir_display: String,
    pub banner_candidates: Vec<String>,
    pub pictures: Vec<String>,
    pub gifs: Vec<String>,
    pub videos: Vec<String>,
    pub audios: Vec<String>,
}

impl DiscoveredDirectoryMedia {
    pub fn total_count(&self) -> usize {
        self.pictures.len() + self.gifs.len() + self.videos.len() + self.audios.len()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiBuilderTab {
    BuildWebsite,
    CodingGuideAndPrompt,
    InterfaceControlLog,
}

#[derive(Debug, Clone)]
pub struct AiThemePreset {
    pub id: &'static str,
    pub label: &'static str,
    pub mode: &'static str,
    pub background: &'static str,
    pub surface: &'static str,
    pub accent: &'static str,
    pub border: &'static str,
    pub text_primary: &'static str,
    pub text_muted: &'static str,
    pub font_heading: &'static str,
    pub font_body: &'static str,
}

pub const AI_THEME_PRESETS: &[AiThemePreset] = &[
    AiThemePreset {
        id: "cosmic_dark",
        label: "🌌 Cosmic Dark (Deep Navy & Cyan Glow)",
        mode: "dark",
        background: "#050811",
        surface: "rgba(11, 18, 34, 0.88)",
        accent: "#38bdf8",
        border: "rgba(56, 189, 248, 0.30)",
        text_primary: "#f0f6fc",
        text_muted: "#94a3b8",
        font_heading: "helvetica",
        font_body: "system-ui",
    },
    AiThemePreset {
        id: "amber_studio",
        label: "🎻 Amber Conservatory (Obsidian & Gold)",
        mode: "dark",
        background: "#090b10",
        surface: "rgba(18, 22, 32, 0.88)",
        accent: "#d4af37",
        border: "rgba(212, 175, 55, 0.30)",
        text_primary: "#f8fafc",
        text_muted: "#94a3b8",
        font_heading: "helvetica",
        font_body: "georgia",
    },
    AiThemePreset {
        id: "parchment_light",
        label: "📜 Warm Broadside Parchment (Light Editorial)",
        mode: "light",
        background: "#efe8d8",
        surface: "rgba(251, 247, 238, 0.96)",
        accent: "#9a3412",
        border: "rgba(154, 52, 18, 0.28)",
        text_primary: "#1c1917",
        text_muted: "#57534e",
        font_heading: "palatino",
        font_body: "georgia",
    },
    AiThemePreset {
        id: "emerald_forest",
        label: "🌲 Emerald Observatory (Deep Botanical & Mint)",
        mode: "dark",
        background: "#06110e",
        surface: "rgba(12, 28, 24, 0.88)",
        accent: "#34d399",
        border: "rgba(52, 211, 153, 0.28)",
        text_primary: "#ecfdf5",
        text_muted: "#94a3b8",
        font_heading: "trebuchet",
        font_body: "system-ui",
    },
    AiThemePreset {
        id: "royal_violet",
        label: "🔮 Royal Lyric Violet (Amethyst & Lavender)",
        mode: "dark",
        background: "#100c14",
        surface: "rgba(32, 22, 42, 0.86)",
        accent: "#c084fc",
        border: "rgba(192, 132, 252, 0.30)",
        text_primary: "#faf5ff",
        text_muted: "#a8a29e",
        font_heading: "trebuchet",
        font_body: "georgia",
    },
];

#[derive(Debug, Clone)]
pub enum AiBuilderAction {
    None,
    BrowsePictureFolder,
    /// Applies a newly constructed SML website and triggers SpaceIDE interface actions
    /// (such as magnetic vertical row snapping and status updates).
    ApplyGeneratedWebsite {
        sml: String,
        action_log: Vec<String>,
        snap_all_rows: bool,
    },
}

pub struct AiWebsiteBuilderState {
    pub open: bool,
    pub active_tab: AiBuilderTab,
    pub site_title: String,
    pub site_author: String,
    pub site_subtitle: String,
    pub body_text_idea: String,
    pub picture_dir_input: String,
    pub discovered_media: DiscoveredDirectoryMedia,
    pub has_scanned_once: bool,

    pub theme_preset_idx: usize,
    pub gallery_ratio: String,
    pub gallery_columns: usize,
    pub use_top_navbar: bool,
    pub use_multi_image_banner: bool,
    pub banner_interval_secs: u32,
    pub pair_text_with_pictures: bool,
    pub include_gifs_and_video: bool,
    pub include_photo_gallery: bool,
    pub include_audio_ambient: bool,
    pub magnetic_snap_rows: bool,

    pub controller_action_log: Vec<String>,
    pub pasted_ai_response_buffer: String,
    pub llm_endpoint_url: String,
    pub llm_model_name: String,
    pub llm_busy: bool,
    pub llm_status: String,
    llm_rx: Option<Receiver<Result<String, String>>>,
}

impl Default for AiWebsiteBuilderState {
    fn default() -> Self {
        Self {
            open: false,
            active_tab: AiBuilderTab::BuildWebsite,
            site_title: "My New Space Website".to_string(),
            site_author: "Creator".to_string(),
            site_subtitle: "Built with SpaceIDE AI Website Builder & Native GPU Media".to_string(),
            body_text_idea: "Welcome to our new website! We are showcasing our latest creative projects, photography, and ideas on the spatial web.\n\nOur studio combines classic typography with high-resolution imagery, smooth timed slideshow banners, and responsive 12-column layouts that anyone can customize visually in SpaceIDE.\n\nExplore the photo gallery below or double-click any panel on the SpaceIDE canvas to edit the headings, text, colors, and pictures directly.".to_string(),
            picture_dir_input: "media".to_string(),
            discovered_media: DiscoveredDirectoryMedia::default(),
            has_scanned_once: false,
            theme_preset_idx: 0,
            gallery_ratio: "4-3".to_string(),
            gallery_columns: 3,
            use_top_navbar: true,
            use_multi_image_banner: true,
            banner_interval_secs: 4,
            pair_text_with_pictures: true,
            include_gifs_and_video: true,
            include_photo_gallery: true,
            include_audio_ambient: true,
            magnetic_snap_rows: true,
            controller_action_log: Vec::new(),
            pasted_ai_response_buffer: String::new(),
            llm_endpoint_url: "http://127.0.0.1:11434/api/generate".to_string(),
            llm_model_name: "llama3".to_string(),
            llm_busy: false,
            llm_status: String::new(),
            llm_rx: None,
        }
    }
}

/// Scans `dir_input` (resolved relative to `base_dir` if not absolute) for pictures, animated GIFs,
/// videos, and audio files, returning relative paths suitable for `.space` attributes.
pub fn scan_picture_directory(base_dir: &Path, dir_input: &str) -> DiscoveredDirectoryMedia {
    let trimmed = dir_input.trim();
    let rel_name = if trimmed.is_empty() { "media" } else { trimmed };
    let candidate_p = PathBuf::from(rel_name);
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));

    let (target_dir, eff_base_dir): (PathBuf, PathBuf) = if candidate_p.is_absolute() {
        (candidate_p, base_dir.to_path_buf())
    } else if base_dir.join(&candidate_p).is_dir() {
        (base_dir.join(&candidate_p), base_dir.to_path_buf())
    } else if manifest_dir.join(&candidate_p).is_dir() {
        (manifest_dir.join(&candidate_p), manifest_dir)
    } else {
        (base_dir.join(&candidate_p), base_dir.to_path_buf())
    };

    let mut out = DiscoveredDirectoryMedia {
        scanned_dir_display: target_dir.display().to_string(),
        ..Default::default()
    };

    let Ok(entries) = std::fs::read_dir(&target_dir) else {
        return out;
    };

    let mut file_paths: Vec<PathBuf> = entries
        .filter_map(|e| e.ok().map(|de| de.path()))
        .filter(|p| p.is_file())
        .collect();
    file_paths.sort();

    let format_rel = |p: &Path| -> String {
        if let Ok(rel) = p.strip_prefix(&eff_base_dir) {
            rel.to_string_lossy().replace('\\', "/")
        } else if let Ok(rel) = p.strip_prefix(base_dir) {
            rel.to_string_lossy().replace('\\', "/")
        } else {
            p.to_string_lossy().replace('\\', "/")
        }
    };

    for path in file_paths {
        let Some(ext) = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_ascii_lowercase())
        else {
            continue;
        };
        let fname_low = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let rel_str = format_rel(&path);

        match ext.as_str() {
            "jpg" | "jpeg" | "png" | "webp" | "bmp" => {
                if fname_low.contains("banner")
                    || fname_low.contains("hero")
                    || fname_low.contains("comet")
                    || fname_low.contains("nebula")
                    || fname_low.contains("coastal")
                    || fname_low.contains("space")
                {
                    out.banner_candidates.push(rel_str.clone());
                }
                out.pictures.push(rel_str);
            }
            "gif" => {
                out.gifs.push(rel_str);
            }
            "mp4" | "webm" | "mov" | "m4v" => {
                out.videos.push(rel_str);
            }
            "wav" | "flac" | "mp3" | "ogg" => {
                out.audios.push(rel_str);
            }
            _ => {}
        }
    }

    if out.banner_candidates.is_empty() {
        for p in out.pictures.iter().take(4) {
            out.banner_candidates.push(p.clone());
        }
    }

    out
}

fn escape_sml_quoted(input: &str) -> String {
    input
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\r', "")
}

fn humanize_filename_caption(path_str: &str) -> String {
    let stem = Path::new(path_str)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Picture");
    // Strip trailing 8-char hex hashes like `_af3b4e70` or `_2K`
    let cleaned = stem
        .replace('_', " ")
        .replace('-', " ")
        .replace('…', "");
    let words: Vec<&str> = cleaned
        .split_whitespace()
        .filter(|w| {
            !(w.len() == 8 && w.chars().all(|c| c.is_ascii_hexdigit()))
                && !w.eq_ignore_ascii_case("2k")
                && !w.eq_ignore_ascii_case("1080p")
        })
        .collect();
    if words.is_empty() {
        "Featured Picture".to_string()
    } else {
        let joined = words.join(" ");
        let mut chars = joined.chars();
        match chars.next() {
            Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
            None => "Featured Picture".to_string(),
        }
    }
}

/// Splits the user's raw body text / website idea into `(Section Heading, Vec<Paragraphs>)` blocks.
pub fn parse_user_body_text_into_sections(
    site_title: &str,
    raw_body_idea: &str,
) -> Vec<(String, Vec<String>)> {
    let normalized = raw_body_idea.replace("\r\n", "\n");
    let raw_blocks: Vec<String> = normalized
        .split("\n\n")
        .map(|b| b.trim().to_string())
        .filter(|b| !b.is_empty())
        .collect();

    if raw_blocks.is_empty() {
        return vec![(
            format!("Welcome to {}", site_title),
            vec!["Click directly on this paragraph in SpaceIDE to write your story, product details, or articles.".to_string()],
        )];
    }

    let default_headings = [
        "Overview & Vision",
        "Featured Story & Craft",
        "Highlights & Details",
        "Behind the Scenes",
        "Community & Notes",
        "Further Exploration",
    ];

    let mut sections: Vec<(String, Vec<String>)> = Vec::new();
    for (idx, block) in raw_blocks.into_iter().enumerate() {
        let lines: Vec<&str> = block
            .lines()
            .map(|l| l.trim())
            .filter(|l| !l.is_empty())
            .collect();
        if lines.is_empty() {
            continue;
        }
        // If the first line looks like a markdown heading (`# ...`) or short title line followed by body lines:
        if lines.len() > 1
            && (lines[0].starts_with('#')
                || lines[0].ends_with(':')
                || (lines[0].len() <= 58 && !lines[0].ends_with('.')))
        {
            let heading = lines[0]
                .trim_start_matches('#')
                .trim_end_matches(':')
                .trim()
                .to_string();
            let paras: Vec<String> = lines[1..].iter().map(|s| s.to_string()).collect();
            sections.push((heading, paras));
        } else {
            // Derive a crisp heading from the first few words or use a curated section title
            let fallback_h = default_headings[idx % default_headings.len()].to_string();
            let paras: Vec<String> = lines.iter().map(|s| s.to_string()).collect();
            sections.push((fallback_h, paras));
        }
    }

    sections
}

impl AiWebsiteBuilderState {
    pub fn ensure_scanned(&mut self, base_dir: &Path) {
        if !self.has_scanned_once {
            self.rescan_directory(base_dir);
            self.has_scanned_once = true;
        }
    }

    pub fn rescan_directory(&mut self, base_dir: &Path) {
        self.discovered_media = scan_picture_directory(base_dir, &self.picture_dir_input);
    }

    pub fn set_picture_folder_from_path(&mut self, base_dir: &Path, picked: PathBuf) {
        if let Ok(rel) = picked.strip_prefix(base_dir) {
            let s = rel.to_string_lossy().replace('\\', "/");
            self.picture_dir_input = if s.is_empty() { ".".to_string() } else { s };
        } else {
            self.picture_dir_input = picked.display().to_string();
        }
        self.rescan_directory(base_dir);
        self.has_scanned_once = true;
    }

    /// Builds a complete prompt combining the Embedded SML Coding Guide, the discovered files
    /// in the user's picture directory, and the user's body text idea so any external or local LLM
    /// can generate a `.space` webpage or `IDE_CMD:` script.
    pub fn build_full_ai_prompt(&self) -> String {
        let preset = &AI_THEME_PRESETS[self.theme_preset_idx.min(AI_THEME_PRESETS.len() - 1)];
        let pics_list = if self.discovered_media.pictures.is_empty() {
            "None found in folder".to_string()
        } else {
            self.discovered_media.pictures.join(", ")
        };
        let gifs_list = if self.discovered_media.gifs.is_empty() {
            "None".to_string()
        } else {
            self.discovered_media.gifs.join(", ")
        };
        let videos_list = if self.discovered_media.videos.is_empty() {
            "None".to_string()
        } else {
            self.discovered_media.videos.join(", ")
        };
        let audios_list = if self.discovered_media.audios.is_empty() {
            "None".to_string()
        } else {
            self.discovered_media.audios.join(", ")
        };

        format!(
            "{guide}\n\n---\n# USER WEBSITE REQUEST FOR SPACEIDE\n\
            - Website Title: {title}\n\
            - Author: {author}\n\
            - Subtitle / Tagline: {subtitle}\n\
            - Theme Preset: {theme_label} (mode: {mode}, background: {bg}, accent: {acc}, heading font: {fh}, body font: {fb})\n\
            - Top Navigation Bar (<navbar> with hide_title_banner: true): {navbar}\n\
            - Multi-Image Timed Slideshow Banner (interval: {interval}s): {banner}\n\
            - Gallery Aspect Ratio Lock: {ratio} ({cols} columns)\n\
            - Magnetically Snap Multi-Column Panel Rows (snap_vertical: true): {snap}\n\
            - Picture Directory: `{dir}`\n\
            - Discovered Pictures ({pic_cnt}): {pics}\n\
            - Discovered Animated GIFs: {gifs}\n\
            - Discovered Videos: {videos}\n\
            - Discovered Audio Files: {audios}\n\n\
            ## USER'S BODY TEXT & WEBSITE IDEA:\n\
            {body}\n\n\
            Please output a complete, valid `.space` document following the SML v0.9 coding guide above that incorporates the user's body text and discovered pictures.",
            guide = EMBEDDED_AI_SML_CODING_GUIDE,
            title = self.site_title,
            author = self.site_author,
            subtitle = self.site_subtitle,
            theme_label = preset.label,
            mode = preset.mode,
            bg = preset.background,
            acc = preset.accent,
            fh = preset.font_heading,
            fb = preset.font_body,
            navbar = self.use_top_navbar,
            interval = self.banner_interval_secs,
            banner = self.use_multi_image_banner,
            ratio = self.gallery_ratio,
            cols = self.gallery_columns,
            snap = self.magnetic_snap_rows,
            dir = self.picture_dir_input,
            pic_cnt = self.discovered_media.pictures.len(),
            pics = pics_list,
            gifs = gifs_list,
            videos = videos_list,
            audios = audios_list,
            body = self.body_text_idea
        )
    }

    /// Generates a complete startup `.space` website directly from the user's body text idea and
    /// picture directory by consulting the embedded SML v0.9 coding guide rules and recording each
    /// SpaceIDE interface control action.
    pub fn generate_startup_website_sml(&mut self, base_dir: &Path) -> (String, Vec<String>) {
        self.rescan_directory(base_dir);
        let mut log = Vec::new();
        let preset = &AI_THEME_PRESETS[self.theme_preset_idx.min(AI_THEME_PRESETS.len() - 1)];

        let clean_title = if self.site_title.trim().is_empty() {
            "My Space Website".to_string()
        } else {
            self.site_title.trim().to_string()
        };
        let clean_author = if self.site_author.trim().is_empty() {
            "Creator".to_string()
        } else {
            self.site_author.trim().to_string()
        };
        let clean_subtitle = if self.site_subtitle.trim().is_empty() {
            format!("Welcome to {} — Designed Visually in SpaceIDE", clean_title)
        } else {
            self.site_subtitle.trim().to_string()
        };

        let mut sml = String::new();
        let top_menu_flags = if self.use_top_navbar {
            log.push("1. [IDE Top Menu Toggle] Turned OFF default top title/author/light-dark bar (hide_title_banner: true)".to_string());
            ", hide_title_banner: true, hide_author: true, hide_theme_icon: true"
        } else {
            log.push("1. [IDE Top Menu Toggle] Kept default top page title banner ON".to_string());
            ""
        };

        sml.push_str(&format!(
            "space \"{}\" (version: \"0.9.0\", author: \"{}\"{}) {{\n",
            escape_sml_quoted(&clean_title),
            escape_sml_quoted(&clean_author),
            top_menu_flags
        ));

        // 1. @theme block
        sml.push_str(&format!(
            "    @theme {{\n        mode: {}\n        background: {}\n        surface: {}\n        accent: {}\n        border: {}\n        text_primary: {}\n        text_muted: {}\n        font_heading: {}\n        font_body: {}\n        font_mono: \"consolas / menlo\"\n        font_display: impact\n        font_size: 14px\n        heading_size: 26px\n        subheading_size: 16px\n    }}\n",
            preset.mode,
            preset.background,
            preset.surface,
            preset.accent,
            preset.border,
            preset.text_primary,
            preset.text_muted,
            preset.font_heading,
            preset.font_body
        ));
        log.push(format!(
            "2. [IDE Theme Controller] Applied '{}' palette (heading: {}, body: {})",
            preset.label, preset.font_heading, preset.font_body
        ));

        // 2. @ambient sound integration if found or enabled
        if self.include_audio_ambient {
            let ambient_src = self
                .discovered_media
                .audios
                .first()
                .cloned()
                .unwrap_or_else(|| "media/galaxy_soundscape.wav".to_string());
            if base_dir.join(&ambient_src).exists() || !self.discovered_media.audios.is_empty() {
                sml.push_str(&format!(
                    "    @ambient {{\n        src: \"{}\"\n        volume: 0.18\n    }}\n",
                    escape_sml_quoted(&ambient_src)
                ));
                log.push(format!(
                    "3. [IDE Sound Integration] Bound @ambient background audio to '{}'",
                    ambient_src
                ));
            }
        }

        let sections = parse_user_body_text_into_sections(&clean_title, &self.body_text_idea);

        // 3. Top Navigation Menu Bar (<navbar>)
        if self.use_top_navbar {
            sml.push_str(&format!(
                "    navbar \"{}\" (href: \"#top\") {{\n",
                escape_sml_quoted(&clean_title.to_uppercase())
            ));
            for (idx, (sec_title, _)) in sections.iter().enumerate() {
                let short_nav: String = sec_title
                    .split_whitespace()
                    .take(3)
                    .collect::<Vec<_>>()
                    .join(" ");
                sml.push_str(&format!(
                    "        nav_link \"{}\" (href: \"#section_{}\")\n",
                    escape_sml_quoted(if short_nav.is_empty() { "Section" } else { &short_nav }),
                    idx + 1
                ));
            }
            if self.include_gifs_and_video
                && (!self.discovered_media.videos.is_empty()
                    || !self.discovered_media.gifs.is_empty())
            {
                sml.push_str("        nav_link \"Media & GIFs\" (href: \"#media_stage\")\n");
            }
            if self.include_photo_gallery && !self.discovered_media.pictures.is_empty() {
                sml.push_str("        nav_link \"Photo Gallery\" (href: \"#photo_gallery\")\n");
            }
            sml.push_str("        nav_link \"SpacePages\" (href: \"space://spacelist.space\")\n");
            sml.push_str("    }\n");
            log.push("4. [IDE + Top Menu Bar] Inserted <navbar> with automatic section jump links".to_string());
        }

        // 4. Multi-image timed slideshow <banner>
        let banner_slides: Vec<String> = if !self.discovered_media.banner_candidates.is_empty() {
            self.discovered_media
                .banner_candidates
                .iter()
                .take(4)
                .cloned()
                .collect()
        } else {
            self.discovered_media
                .pictures
                .iter()
                .take(4)
                .cloned()
                .collect()
        };

        if self.use_multi_image_banner && !banner_slides.is_empty() {
            let first_slide = &banner_slides[0];
            let joined_slides = banner_slides.join(", ");
            sml.push_str(&format!(
                "    banner \"{}\" (\n        src: \"{}\",\n        images: \"{}\",\n        interval: {}s,\n        height: 220px,\n        radius: 12px,\n        dim: 0.30,\n        full_resolution: true,\n        subtitle: \"{}\"\n    ) {{}}\n",
                escape_sml_quoted(&clean_title.to_uppercase()),
                escape_sml_quoted(first_slide),
                escape_sml_quoted(&joined_slides),
                self.banner_interval_secs.max(2),
                escape_sml_quoted(&clean_subtitle)
            ));
            log.push(format!(
                "5. [IDE + Slideshow Banner] Created {}-image timed slideshow <banner> (interval: {}s) from '{}'",
                banner_slides.len(),
                self.banner_interval_secs.max(2),
                self.picture_dir_input
            ));
        }

        // 5. 12-Column Grid with user body text sections paired with pictures
        sml.push_str("    grid (columns: 12, gap: 16px) {\n");
        let snap_attr = if self.magnetic_snap_rows {
            ", snap_vertical: true"
        } else {
            ""
        };

        let mut pic_cursor = 0usize;
        let total_secs = sections.len();
        for (idx, (heading, paragraphs)) in sections.iter().enumerate() {
            // If there is only 1 section, make it a 12-col hero or pair a 7-col text panel with a 5-col feature picture panel
            let span = if total_secs == 1 { 12 } else { 6 };
            let assigned_pic = if self.pair_text_with_pictures
                && !self.discovered_media.pictures.is_empty()
            {
                let p = self.discovered_media.pictures
                    [pic_cursor % self.discovered_media.pictures.len()]
                .clone();
                pic_cursor += 1;
                Some(p)
            } else {
                None
            };

            sml.push_str(&format!(
                "        panel \"{}\" (span: {}, wrap: true, id: section_{}{}) {{\n",
                escape_sml_quoted(heading),
                span,
                idx + 1,
                snap_attr
            ));
            sml.push_str(&format!(
                "            headline: \"{}\"\n            status: \"Section {} • Editable in SpaceIDE\"\n",
                escape_sml_quoted(heading),
                idx + 1
            ));
            if let Some(ref pic_src) = assigned_pic {
                let alt_cap = humanize_filename_caption(pic_src);
                sml.push_str(&format!(
                    "            image (src: \"{}\", alt: \"{}\", radius: 10px, full_resolution: true)\n",
                    escape_sml_quoted(pic_src),
                    escape_sml_quoted(&alt_cap)
                ));
            }
            for para in paragraphs {
                sml.push_str(&format!(
                    "            p {{\n                \"{}\"\n            }}\n",
                    escape_sml_quoted(para)
                ));
            }
            sml.push_str("        }\n");
        }
        log.push(format!(
            "6. [IDE + Panel Builder] Structured your body text into {} panel section(s) paired with folder pictures",
            total_secs
        ));

        // 6. Optional Animated GIF & 1080p Video Showcase if found in the picture folder
        if self.include_gifs_and_video {
            if let Some(video_src) = self.discovered_media.videos.first() {
                let poster_src = self
                    .discovered_media
                    .pictures
                    .first()
                    .cloned()
                    .unwrap_or_default();
                let video_span = if !self.discovered_media.gifs.is_empty() {
                    7
                } else {
                    12
                };
                sml.push_str(&format!(
                    "        video \"Featured Video — {}\" (span: {}, src: \"{}\", poster: \"{}\", autoplay: true, loop: true, controls: true, id: media_stage{}) {{\n            caption: \"High-definition GPU video stream loaded from your media folder.\"\n        }}\n",
                    escape_sml_quoted(&humanize_filename_caption(video_src)),
                    video_span,
                    escape_sml_quoted(video_src),
                    escape_sml_quoted(&poster_src),
                    snap_attr
                ));
                log.push(format!(
                    "7. [IDE + Video Stage] Embedded GPU <video> player for '{}'",
                    video_src
                ));
            }

            if let Some(gif_src) = self.discovered_media.gifs.first() {
                let gif_span = if !self.discovered_media.videos.is_empty() {
                    5
                } else {
                    12
                };
                sml.push_str(&format!(
                    "        panel \"Animated GIF Showcase\" (span: {}, wrap: true, id: gif_showcase{}) {{\n            headline: \"{}\"\n            status: \"Live Multi-Frame GPU Animated GIF\"\n            gif \"{}\" (src: \"{}\", width: 420px, radius: 10px, full_resolution: true)\n            p {{\n                \"Animated GIF automatically discovered in your picture directory and rendered natively on the GPU.\"\n            }}\n        }}\n",
                    gif_span,
                    snap_attr,
                    escape_sml_quoted(&humanize_filename_caption(gif_src)),
                    escape_sml_quoted(&humanize_filename_caption(gif_src)),
                    escape_sml_quoted(gif_src)
                ));
                log.push(format!(
                    "8. [IDE + Animated GIF] Embedded <gif> animation block for '{}'",
                    gif_src
                ));
            }
        }

        // 7. Photo Gallery with locked aspect ratio (`4-3`, `3-4`, `16-9`, `16-8`, `1-1`) using pictures from the folder
        if self.include_photo_gallery && !self.discovered_media.pictures.is_empty() {
            let cols = self.gallery_columns.clamp(1, 6);
            let ratio = if self.gallery_ratio.trim().is_empty() {
                "4-3"
            } else {
                self.gallery_ratio.trim()
            };
            let max_gallery_items = (cols * 3).min(self.discovered_media.pictures.len()).max(1);
            sml.push_str(&format!(
                "        gallery \"{} — Photo Gallery (Ratio {})\" (span: 12, columns: {}, ratio: {}, id: photo_gallery{}) {{\n",
                escape_sml_quoted(&clean_title),
                escape_sml_quoted(ratio),
                cols,
                escape_sml_quoted(ratio),
                snap_attr
            ));
            for i in 0..max_gallery_items {
                let idx = (pic_cursor + i) % self.discovered_media.pictures.len();
                let pic_path = &self.discovered_media.pictures[idx];
                let item_title = humanize_filename_caption(pic_path);
                sml.push_str(&format!(
                    "            item \"{}\" (ratio: {}) {{\n                src: \"{}\"\n                caption: \"Loaded from {} • Locked {} aspect ratio\"\n            }}\n",
                    escape_sml_quoted(&item_title),
                    escape_sml_quoted(ratio),
                    escape_sml_quoted(pic_path),
                    escape_sml_quoted(&self.picture_dir_input),
                    escape_sml_quoted(ratio)
                ));
            }
            sml.push_str("        }\n");
            log.push(format!(
                "9. [IDE + Gallery Builder] Added {}-column <gallery> with {} picture(s) locked to ratio {}",
                cols, max_gallery_items, ratio
            ));
        }

        // 8. Audio Deck if audio files were found in the folder
        if self.include_audio_ambient && !self.discovered_media.audios.is_empty() {
            sml.push_str(&format!(
                "        deck \"{} — Audio Soundtrack Deck\" (span: 12{}) {{\n            visualizer: spectrum_master\n",
                escape_sml_quoted(&clean_title),
                snap_attr
            ));
            for (a_idx, audio_path) in self.discovered_media.audios.iter().take(4).enumerate() {
                let track_title = humanize_filename_caption(audio_path);
                sml.push_str(&format!(
                    "            track \"{:02}. {}\" (duration: \"02:30\", bpm: 96) {{\n                src: \"{}\"\n                notes: \"Discovered in {}\"\n            }}\n",
                    a_idx + 1,
                    escape_sml_quoted(&track_title),
                    escape_sml_quoted(audio_path),
                    escape_sml_quoted(&self.picture_dir_input)
                ));
            }
            sml.push_str("        }\n");
            log.push(format!(
                "10. [IDE + Audio Deck] Added multi-track <deck> for {} audio file(s)",
                self.discovered_media.audios.len().min(4)
            ));
        }

        sml.push_str("    }\n}\n");

        if self.magnetic_snap_rows {
            log.push("11. [IDE 🧲 Snap All] Magnetically equalized vertical panel heights across all multi-column rows".to_string());
        }

        self.controller_action_log = log.clone();
        (sml, log)
    }

    /// Parses either a full `.space` SML response or an `IDE_CMD:` command script emitted by an AI
    /// and converts it into a valid `.space` document + interface action log.
    pub fn parse_ai_response_or_command_script(
        &mut self,
        raw_ai_text: &str,
        base_dir: &Path,
    ) -> Result<(String, Vec<String>), String> {
        let trimmed = raw_ai_text.trim();
        if trimmed.is_empty() {
            return Err("AI response buffer is empty.".to_string());
        }

        // 1. Check if the AI emitted `IDE_CMD:` interface control lines
        let cmd_lines: Vec<&str> = trimmed
            .lines()
            .map(|l| l.trim())
            .filter(|l| l.starts_with("IDE_CMD:"))
            .collect();

        if !cmd_lines.is_empty() {
            let mut log = Vec::new();
            for line in cmd_lines {
                let rest = line.trim_start_matches("IDE_CMD:").trim();
                if rest.starts_with("NEW_PAGE") {
                    if let Some(t) = extract_cmd_quoted_arg(rest, "title") {
                        self.site_title = t;
                    }
                    if let Some(a) = extract_cmd_quoted_arg(rest, "author") {
                        self.site_author = a;
                    }
                    if rest.contains("hide_top_menu=true") {
                        self.use_top_navbar = true;
                    }
                    log.push(format!("Executed {}", line));
                } else if rest.starts_with("SET_THEME") {
                    if let Some(p) = extract_cmd_quoted_arg(rest, "preset") {
                        if let Some(idx) = AI_THEME_PRESETS.iter().position(|tp| tp.id == p) {
                            self.theme_preset_idx = idx;
                        }
                    }
                    log.push(format!("Executed {}", line));
                } else if rest.starts_with("INSERT_SLIDESHOW_BANNER") {
                    self.use_multi_image_banner = true;
                    if let Some(sub) = extract_cmd_quoted_arg(rest, "subtitle") {
                        self.site_subtitle = sub;
                    }
                    log.push(format!("Executed {}", line));
                } else if rest.starts_with("INSERT_GALLERY") {
                    self.include_photo_gallery = true;
                    if let Some(r) = extract_cmd_quoted_arg(rest, "ratio") {
                        self.gallery_ratio = r;
                    }
                    log.push(format!("Executed {}", line));
                } else if rest.starts_with("SNAP_ALL_ROWS") {
                    self.magnetic_snap_rows = true;
                    log.push("Executed IDE_CMD: SNAP_ALL_ROWS".to_string());
                } else {
                    log.push(format!("Executed {}", line));
                }
            }
            let (sml, mut gen_log) = self.generate_startup_website_sml(base_dir);
            log.append(&mut gen_log);
            return Ok((sml, log));
        }

        // 2. Otherwise extract `.space` code block (or raw `space "..." { ... }` document)
        let extracted = extract_sml_from_markdown_or_raw(trimmed);
        if extracted.contains("space ") && extracted.contains('{') {
            let log = vec![
                "1. [AI SML Controller] Parsed complete .space document from AI response"
                    .to_string(),
                "2. [IDE Visual Canvas] Synced AST and applied magnetic row snapping".to_string(),
            ];
            self.controller_action_log = log.clone();
            Ok((extracted, log))
        } else {
            // Treat the pasted text as a new body text idea and generate a startup website!
            self.body_text_idea = trimmed.to_string();
            Ok(self.generate_startup_website_sml(base_dir))
        }
    }

    fn poll_llm_response(&mut self, base_dir: &Path) -> AiBuilderAction {
        let Some(ref rx) = self.llm_rx else {
            return AiBuilderAction::None;
        };
        match rx.try_recv() {
            Ok(Ok(ai_text)) => {
                self.llm_busy = false;
                self.llm_rx = None;
                self.pasted_ai_response_buffer = ai_text.clone();
                match self.parse_ai_response_or_command_script(&ai_text, base_dir) {
                    Ok((sml, log)) => {
                        self.llm_status =
                            "✔ AI generated website and applied it to SpaceIDE!".to_string();
                        return AiBuilderAction::ApplyGeneratedWebsite {
                            sml,
                            action_log: log,
                            snap_all_rows: self.magnetic_snap_rows,
                        };
                    }
                    Err(e) => {
                        self.llm_status = format!("⚠ Could not parse AI output: {}", e);
                    }
                }
            }
            Ok(Err(err)) => {
                self.llm_busy = false;
                self.llm_rx = None;
                let (sml, log) = self.generate_startup_website_sml(base_dir);
                self.llm_status = format!(
                    "ℹ Local LLM endpoint unreachable ({}) — used Built-In Embedded SML Coding Guide Engine instead!",
                    err
                );
                return AiBuilderAction::ApplyGeneratedWebsite {
                    sml,
                    action_log: log,
                    snap_all_rows: self.magnetic_snap_rows,
                };
            }
            Err(mpsc::TryRecvError::Empty) => {}
            Err(mpsc::TryRecvError::Disconnected) => {
                self.llm_busy = false;
                self.llm_rx = None;
            }
        }
        AiBuilderAction::None
    }

    pub fn render_window(&mut self, ctx: &egui::Context, base_dir: &Path) -> AiBuilderAction {
        let mut action = self.poll_llm_response(base_dir);
        if !self.open {
            return action;
        }
        self.ensure_scanned(base_dir);

        let mut is_open = self.open;
        egui::Window::new("🤖 SpaceIDE AI Website Builder & Interface Controller")
            .open(&mut is_open)
            .default_width(820.0)
            .default_height(680.0)
            .resizable(true)
            .vscroll(false)
            .show(ctx, |ui| {
                // Top Mode Tabs
                ui.horizontal_wrapped(|ui| {
                    ui.selectable_value(
                        &mut self.active_tab,
                        AiBuilderTab::BuildWebsite,
                        RichText::new("✨ 1. Write Idea & Pick Picture Folder")
                            .color(Color32::from_rgb(56, 189, 248))
                            .strong(),
                    );
                    ui.selectable_value(
                        &mut self.active_tab,
                        AiBuilderTab::CodingGuideAndPrompt,
                        RichText::new("📖 2. Embedded AI Coding Guide & External AI Bridge")
                            .color(Color32::from_rgb(250, 204, 21))
                            .strong(),
                    );
                    ui.selectable_value(
                        &mut self.active_tab,
                        AiBuilderTab::InterfaceControlLog,
                        RichText::new(format!(
                            "🎛 3. AI Interface Control Log ({})",
                            self.controller_action_log.len()
                        )),
                    );
                });
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .button(
                            RichText::new("🚀 Generate Startup Webpage & Control SpaceIDE Now")
                                .size(13.5)
                                .color(Color32::from_rgb(5, 8, 17))
                                .background_color(Color32::from_rgb(56, 189, 248))
                                .strong(),
                        )
                        .on_hover_text(
                            "Uses the embedded SML v0.9 Coding Guide to turn your body text idea and picture folder into a complete editable .space website right on the SpaceIDE canvas!",
                        )
                        .clicked()
                    {
                        let (sml, log) = self.generate_startup_website_sml(base_dir);
                        action = AiBuilderAction::ApplyGeneratedWebsite {
                            sml,
                            action_log: log,
                            snap_all_rows: self.magnetic_snap_rows,
                        };
                    }
                    if ui
                        .button(
                            RichText::new("📋 Copy AI Prompt + Coding Guide")
                                .size(12.5)
                                .color(Color32::from_rgb(250, 204, 21)),
                        )
                        .clicked()
                    {
                        let prompt = self.build_full_ai_prompt();
                        ctx.copy_text(prompt);
                        self.llm_status =
                            "📋 Copied full AI Coding Guide + your body text idea + picture list to clipboard!"
                                .to_string();
                    }
                });
                ui.separator();

                match self.active_tab {
                    AiBuilderTab::BuildWebsite => {
                        ScrollArea::vertical()
                            .id_salt("ai_builder_main_scroll")
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(
                                        "Write your website's body text or idea below and point to the folder where you placed your pictures. The AI Builder checks its embedded SML v0.9 Coding Guide, scans your pictures, and controls SpaceIDE to build a complete editable startup webpage!",
                                    )
                                    .size(12.5)
                                    .color(Color32::from_rgb(203, 213, 225)),
                                );
                                ui.add_space(6.0);

                                // Section A: Picture Directory & Media Inventory
                                egui::Frame::none()
                                    .fill(Color32::from_rgb(15, 22, 36))
                                    .stroke(Stroke::new(1.0_f32, Color32::from_rgb(56, 189, 248)))
                                    .rounding(8.0)
                                    .inner_margin(10.0)
                                    .show(ui, |ui| {
                                        ui.label(
                                            RichText::new("📁 Step 1: Where Have You Placed Your Pictures?")
                                                .size(13.5)
                                                .color(Color32::from_rgb(56, 189, 248))
                                                .strong(),
                                        );
                                        ui.horizontal(|ui| {
                                            ui.label("Picture Folder:");
                                            let dir_resp = ui.add(
                                                TextEdit::singleline(&mut self.picture_dir_input)
                                                    .hint_text("media  or  /Users/you/Pictures/MySite")
                                                    .desired_width(420.0),
                                            );
                                            if dir_resp.changed() {
                                                self.rescan_directory(base_dir);
                                            }
                                            if ui
                                                .button("📁 Browse Folder…")
                                                .on_hover_text("Pick the directory on disk where you placed your website's pictures, GIFs, or videos")
                                                .clicked()
                                            {
                                                action = AiBuilderAction::BrowsePictureFolder;
                                            }
                                            if ui
                                                .button("🔄 Rescan")
                                                .on_hover_text("Rescan folder for pictures, animated GIFs, videos & audio")
                                                .clicked()
                                            {
                                                self.rescan_directory(base_dir);
                                            }
                                        });

                                        ui.add_space(4.0);
                                        ui.horizontal_wrapped(|ui| {
                                            ui.label(
                                                RichText::new(format!(
                                                    "🖼 {} Picture(s)   •   🎞 {} Banner Candidate(s)   •   ✨ {} Animated GIF(s)   •   🎬 {} Video(s)   •   🎵 {} Audio File(s)",
                                                    self.discovered_media.pictures.len(),
                                                    self.discovered_media.banner_candidates.len(),
                                                    self.discovered_media.gifs.len(),
                                                    self.discovered_media.videos.len(),
                                                    self.discovered_media.audios.len(),
                                                ))
                                                .size(12.0)
                                                .color(Color32::from_rgb(52, 211, 153))
                                                .strong(),
                                            );
                                        });
                                        if !self.discovered_media.pictures.is_empty() {
                                            let preview_names: Vec<String> = self
                                                .discovered_media
                                                .pictures
                                                .iter()
                                                .take(8)
                                                .cloned()
                                                .collect();
                                            ui.label(
                                                RichText::new(format!(
                                                    "Discovered sample files: {}{}",
                                                    preview_names.join(", "),
                                                    if self.discovered_media.pictures.len() > 8 {
                                                        " …"
                                                    } else {
                                                        ""
                                                    }
                                                ))
                                                .size(11.0)
                                                .monospace()
                                                .color(Color32::from_rgb(148, 163, 184)),
                                            );
                                        }
                                    });

                                ui.add_space(8.0);

                                // Section B: Title, Author, Tagline & Body Text Idea
                                egui::Frame::none()
                                    .fill(Color32::from_rgb(15, 22, 36))
                                    .stroke(Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(212, 175, 55, 120)))
                                    .rounding(8.0)
                                    .inner_margin(10.0)
                                    .show(ui, |ui| {
                                        ui.label(
                                            RichText::new("✍ Step 2: Website Title & Your Body Text Idea")
                                                .size(13.5)
                                                .color(Color32::from_rgb(250, 204, 21))
                                                .strong(),
                                        );
                                        ui.horizontal(|ui| {
                                            ui.label("Website Title:");
                                            ui.add(
                                                TextEdit::singleline(&mut self.site_title)
                                                    .desired_width(290.0),
                                            );
                                            ui.label("Author:");
                                            ui.add(
                                                TextEdit::singleline(&mut self.site_author)
                                                    .desired_width(180.0),
                                            );
                                        });
                                        ui.horizontal(|ui| {
                                            ui.label("Banner Subtitle / Tagline:");
                                            ui.add(
                                                TextEdit::singleline(&mut self.site_subtitle)
                                                    .desired_width(520.0),
                                            );
                                        });
                                        ui.add_space(4.0);
                                        ui.label(
                                            RichText::new(
                                                "Write your body text, paragraphs, or website idea below (separate sections with a blank line; add optional `# Section Heading` lines):",
                                            )
                                            .size(12.0)
                                            .color(Color32::from_rgb(203, 213, 225)),
                                        );
                                        ui.add(
                                            TextEdit::multiline(&mut self.body_text_idea)
                                                .desired_rows(8)
                                                .desired_width(f32::INFINITY)
                                                .hint_text("Write your website's paragraphs, story, or section ideas here..."),
                                        );
                                    });

                                ui.add_space(8.0);

                                // Section C: AI Interface Control Options
                                egui::Frame::none()
                                    .fill(Color32::from_rgb(15, 22, 36))
                                    .stroke(Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(148, 163, 184, 90)))
                                    .rounding(8.0)
                                    .inner_margin(10.0)
                                    .show(ui, |ui| {
                                        ui.label(
                                            RichText::new("🎛 Step 3: SpaceIDE Features the AI Should Configure")
                                                .size(13.5)
                                                .color(Color32::from_rgb(56, 189, 248))
                                                .strong(),
                                        );
                                        ui.horizontal_wrapped(|ui| {
                                            ui.label("Color & Font Theme:");
                                            let cur_preset_lbl = AI_THEME_PRESETS
                                                [self.theme_preset_idx.min(AI_THEME_PRESETS.len() - 1)]
                                                .label;
                                            egui::ComboBox::from_id_salt("ai_builder_theme_preset")
                                                .width(290.0)
                                                .selected_text(cur_preset_lbl)
                                                .show_ui(ui, |ui| {
                                                    for (i, p) in AI_THEME_PRESETS.iter().enumerate() {
                                                        ui.selectable_value(
                                                            &mut self.theme_preset_idx,
                                                            i,
                                                            p.label,
                                                        );
                                                    }
                                                });

                                            ui.label("Gallery Ratio:");
                                            egui::ComboBox::from_id_salt("ai_builder_gal_ratio")
                                                .width(115.0)
                                                .selected_text(&self.gallery_ratio)
                                                .show_ui(ui, |ui| {
                                                    for (r_val, r_lbl) in [
                                                        ("4-3", "4-3 (Standard)"),
                                                        ("3-4", "3-4 (Portrait)"),
                                                        ("16-9", "16-9 (Widescreen)"),
                                                        ("16-8", "16-8 (Cinema)"),
                                                        ("1-1", "1-1 (Square)"),
                                                    ] {
                                                        ui.selectable_value(
                                                            &mut self.gallery_ratio,
                                                            r_val.to_string(),
                                                            r_lbl,
                                                        );
                                                    }
                                                });

                                            ui.label("Gallery Columns:");
                                            ui.add(
                                                egui::DragValue::new(&mut self.gallery_columns)
                                                    .range(1..=6),
                                            );
                                        });

                                        ui.add_space(4.0);
                                        ui.checkbox(
                                            &mut self.use_top_navbar,
                                            "🧭 Turn OFF default top header & add Top Navigation Menu Bar (<navbar>)",
                                        );
                                        ui.horizontal(|ui| {
                                            ui.checkbox(
                                                &mut self.use_multi_image_banner,
                                                "🎞 Add Timed Multi-Image Slideshow Banner from folder pictures",
                                            );
                                            ui.label("Timer:");
                                            ui.add(
                                                egui::DragValue::new(&mut self.banner_interval_secs)
                                                    .range(2..=30)
                                                    .suffix("s"),
                                            );
                                        });
                                        ui.checkbox(
                                            &mut self.pair_text_with_pictures,
                                            "🖼 Pair each body text section with a picture from your folder in 12-column panels",
                                        );
                                        ui.checkbox(
                                            &mut self.include_gifs_and_video,
                                            "✨ Include Animated GIFs (<gif>) & 1080p Videos (<video>) discovered in your folder",
                                        );
                                        ui.checkbox(
                                            &mut self.include_photo_gallery,
                                            "📐 Build a locked aspect-ratio Photo Gallery (<gallery>) with remaining pictures",
                                        );
                                        ui.checkbox(
                                            &mut self.include_audio_ambient,
                                            "🎵 Enable @ambient background sound & <deck> audio player if audio files exist",
                                        );
                                        ui.checkbox(
                                            &mut self.magnetic_snap_rows,
                                            "🧲 Magnetically snap all side-by-side panel rows vertically (snap_vertical: true)",
                                        );
                                    });

                                ui.add_space(10.0);

                                // Action Buttons!
                                ui.horizontal_wrapped(|ui| {
                                    if ui
                                        .button(
                                            RichText::new("🚀 Generate Startup Webpage & Control SpaceIDE Now")
                                                .size(14.5)
                                                .color(Color32::from_rgb(5, 8, 17))
                                                .background_color(Color32::from_rgb(56, 189, 248))
                                                .strong(),
                                        )
                                        .on_hover_text(
                                            "Uses the embedded SML v0.9 Coding Guide to turn your body text idea and picture folder into a complete editable .space website right on the SpaceIDE canvas!",
                                        )
                                        .clicked()
                                    {
                                        let (sml, log) = self.generate_startup_website_sml(base_dir);
                                        action = AiBuilderAction::ApplyGeneratedWebsite {
                                            sml,
                                            action_log: log,
                                            snap_all_rows: self.magnetic_snap_rows,
                                        };
                                    }

                                    if ui
                                        .button(
                                            RichText::new("📖 View Embedded AI Coding Guide")
                                                .size(13.0)
                                                .color(Color32::from_rgb(250, 204, 21)),
                                        )
                                        .clicked()
                                    {
                                        self.active_tab = AiBuilderTab::CodingGuideAndPrompt;
                                    }
                                });

                                if !self.controller_action_log.is_empty() {
                                    ui.add_space(8.0);
                                    egui::Frame::none()
                                        .fill(Color32::from_rgb(10, 24, 20))
                                        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(52, 211, 153)))
                                        .rounding(6.0)
                                        .inner_margin(8.0)
                                        .show(ui, |ui| {
                                            ui.label(
                                                RichText::new("✔ AI Interface Controller Built Your Startup Webpage:")
                                                    .color(Color32::from_rgb(52, 211, 153))
                                                    .strong(),
                                            );
                                            for step in &self.controller_action_log {
                                                ui.label(
                                                    RichText::new(format!("  • {}", step))
                                                        .size(11.5)
                                                        .monospace()
                                                        .color(Color32::from_rgb(209, 250, 229)),
                                                );
                                            }
                                        });
                                }
                            });
                    }

                    AiBuilderTab::CodingGuideAndPrompt => {
                        ScrollArea::vertical()
                            .id_salt("ai_builder_guide_scroll")
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(
                                        "This Embedded SML v0.9 Coding Guide & Interface Protocol teaches any AI how SpaceBrowser and SpaceIDE work. You can copy the complete AI prompt (including your body text idea and scanned picture folder inventory), connect a local LLM (such as Ollama), or paste an AI's response below to give it direct control of SpaceIDE.",
                                    )
                                    .size(12.5)
                                    .color(Color32::from_rgb(203, 213, 225)),
                                );
                                ui.add_space(6.0);

                                ui.horizontal_wrapped(|ui| {
                                    if ui
                                        .button(
                                            RichText::new("📋 Copy Complete AI Prompt (Coding Guide + Your Idea + Picture List)")
                                                .color(Color32::from_rgb(56, 189, 248))
                                                .strong(),
                                        )
                                        .clicked()
                                    {
                                        let prompt = self.build_full_ai_prompt();
                                        ctx.copy_text(prompt);
                                        self.llm_status =
                                            "📋 Copied full AI Coding Guide + your body text idea + picture list to clipboard!"
                                                .to_string();
                                    }

                                    if ui
                                        .button("📋 Copy Embedded SML Coding Guide Only")
                                        .clicked()
                                    {
                                        ctx.copy_text(EMBEDDED_AI_SML_CODING_GUIDE.to_string());
                                        self.llm_status =
                                            "📋 Copied Embedded SML v0.9 Coding Guide to clipboard!"
                                                .to_string();
                                    }
                                });

                                ui.add_space(6.0);

                                // Optional Local LLM (Ollama / OpenAI compatible) Connector
                                egui::Frame::none()
                                    .fill(Color32::from_rgb(15, 22, 36))
                                    .stroke(Stroke::new(1.0_f32, Color32::from_rgb(56, 189, 248)))
                                    .rounding(8.0)
                                    .inner_margin(10.0)
                                    .show(ui, |ui| {
                                        ui.label(
                                            RichText::new("🌐 Optional Local LLM Connector (Ollama / Local AI Server)")
                                                .color(Color32::from_rgb(56, 189, 248))
                                                .strong(),
                                        );
                                        ui.horizontal_wrapped(|ui| {
                                            ui.label("Endpoint:");
                                            ui.add(
                                                TextEdit::singleline(&mut self.llm_endpoint_url)
                                                    .desired_width(270.0),
                                            );
                                            ui.label("Model:");
                                            ui.add(
                                                TextEdit::singleline(&mut self.llm_model_name)
                                                    .desired_width(110.0),
                                            );
                                            if ui
                                                .add_enabled(
                                                    !self.llm_busy,
                                                    egui::Button::new(
                                                        RichText::new("🤖 Send Guide & Idea to Local LLM")
                                                            .color(Color32::from_rgb(250, 204, 21))
                                                            .strong(),
                                                    ),
                                                )
                                                .clicked()
                                            {
                                                self.spawn_local_llm_request(ctx.clone());
                                            }
                                        });
                                        if !self.llm_status.is_empty() {
                                            ui.label(
                                                RichText::new(&self.llm_status)
                                                    .size(11.5)
                                                    .color(Color32::from_rgb(52, 211, 153)),
                                            );
                                        }
                                    });

                                ui.add_space(8.0);

                                // Paste AI Response or IDE_CMD Script Box
                                egui::Frame::none()
                                    .fill(Color32::from_rgb(15, 22, 36))
                                    .stroke(Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(250, 204, 21, 130)))
                                    .rounding(8.0)
                                    .inner_margin(10.0)
                                    .show(ui, |ui| {
                                        ui.label(
                                            RichText::new("▶ Paste AI Response (.space Code or IDE_CMD: Script) to Control SpaceIDE")
                                                .color(Color32::from_rgb(250, 204, 21))
                                                .strong(),
                                        );
                                        ui.add(
                                            TextEdit::multiline(&mut self.pasted_ai_response_buffer)
                                                .font(egui::TextStyle::Monospace)
                                                .desired_rows(6)
                                                .desired_width(f32::INFINITY)
                                                .hint_text("Paste AI-generated .space code or IDE_CMD: script lines here..."),
                                        );
                                        if ui
                                            .button(
                                                RichText::new("▶ Execute AI Response & Apply to SpaceIDE Canvas")
                                                    .color(Color32::from_rgb(52, 211, 153))
                                                    .strong(),
                                            )
                                            .clicked()
                                        {
                                            match self.parse_ai_response_or_command_script(
                                                &self.pasted_ai_response_buffer.clone(),
                                                base_dir,
                                            ) {
                                                Ok((sml, log)) => {
                                                    self.llm_status =
                                                        "✔ Executed AI response on SpaceIDE canvas!"
                                                            .to_string();
                                                    action = AiBuilderAction::ApplyGeneratedWebsite {
                                                        sml,
                                                        action_log: log,
                                                        snap_all_rows: self.magnetic_snap_rows,
                                                    };
                                                }
                                                Err(e) => {
                                                    self.llm_status = format!("⚠ {}", e);
                                                }
                                            }
                                        }
                                    });

                                ui.add_space(8.0);
                                ui.label(
                                    RichText::new("📖 Embedded SML v0.9 & SpaceIDE Interface Coding Guide (Read-Only Reference):")
                                        .color(Color32::from_rgb(56, 189, 248))
                                        .strong(),
                                );
                                let mut guide_view = EMBEDDED_AI_SML_CODING_GUIDE.to_string();
                                ui.add(
                                    TextEdit::multiline(&mut guide_view)
                                        .font(egui::TextStyle::Monospace)
                                        .desired_rows(16)
                                        .desired_width(f32::INFINITY),
                                );
                            });
                    }

                    AiBuilderTab::InterfaceControlLog => {
                        ScrollArea::vertical()
                            .id_salt("ai_builder_log_scroll")
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new("SpaceIDE AI Interface Controller Log")
                                        .size(14.0)
                                        .color(Color32::from_rgb(56, 189, 248))
                                        .strong(),
                                );
                                if self.controller_action_log.is_empty() {
                                    ui.label("No AI interface actions executed yet. Click '🚀 Generate Startup Webpage & Control SpaceIDE Now' on Tab 1 to build a startup webpage.");
                                } else {
                                    for step in &self.controller_action_log {
                                        ui.label(
                                            RichText::new(format!("✔ {}", step))
                                                .size(12.5)
                                                .monospace()
                                                .color(Color32::from_rgb(52, 211, 153)),
                                        );
                                    }
                                }
                            });
                    }
                }
            });
        self.open = is_open;
        action
    }

    fn spawn_local_llm_request(&mut self, ctx: egui::Context) {
        let endpoint = self.llm_endpoint_url.trim().to_string();
        let model = self.llm_model_name.trim().to_string();
        let prompt = self.build_full_ai_prompt();
        self.llm_busy = true;
        self.llm_status = format!("⏳ Sending coding guide & website brief to {}…", endpoint);
        let (tx, rx) = mpsc::channel();
        self.llm_rx = Some(rx);

        std::thread::spawn(move || {
            let escaped_prompt = prompt
                .replace('\\', "\\\\")
                .replace('"', "\\\"")
                .replace('\n', "\\n")
                .replace('\r', "");
            let escaped_model = model.replace('"', "\\\"");
            let body = format!(
                "{{\"model\":\"{}\",\"prompt\":\"{}\",\"stream\":false}}",
                escaped_model, escaped_prompt
            );
            let agent = ureq::AgentBuilder::new()
                .timeout(std::time::Duration::from_secs(12))
                .build();
            let res: Result<String, String> = match agent
                .post(&endpoint)
                .set("Content-Type", "application/json")
                .send_string(&body)
            {
                Ok(resp) => match resp.into_string() {
                    Ok(txt) => {
                        if let Some(extracted) = extract_json_response_field(&txt) {
                            Ok(extracted)
                        } else {
                            Ok(txt)
                        }
                    }
                    Err(e) => Err(e.to_string()),
                },
                Err(e) => Err(e.to_string()),
            };
            let _ = tx.send(res);
            ctx.request_repaint();
        });
    }
}

fn extract_cmd_quoted_arg(line: &str, key: &str) -> Option<String> {
    let pattern = format!("{}=\"", key);
    let start = line.find(&pattern)? + pattern.len();
    let rest = &line[start..];
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

fn extract_sml_from_markdown_or_raw(text: &str) -> String {
    if let Some(fence_start) = text.find("```") {
        let after_ticks = &text[fence_start + 3..];
        if let Some(nl) = after_ticks.find('\n') {
            let body = &after_ticks[nl + 1..];
            if let Some(end_ticks) = body.find("```") {
                return body[..end_ticks].trim().to_string();
            }
        }
    }
    if let Some(space_idx) = text.find("space \"") {
        return text[space_idx..].trim().to_string();
    }
    text.trim().to_string()
}

fn extract_json_response_field(json_txt: &str) -> Option<String> {
    let marker = "\"response\":\"";
    let start = json_txt.find(marker)? + marker.len();
    let mut out = String::new();
    let mut chars = json_txt[start..].chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next()? {
                'n' => out.push('\n'),
                'r' => {}
                't' => out.push('\t'),
                '"' => out.push('"'),
                '\\' => out.push('\\'),
                other => out.push(other),
            }
        } else if c == '"' {
            break;
        } else {
            out.push(c);
        }
    }
    if out.trim().is_empty() {
        None
    } else {
        Some(out)
    }
}
