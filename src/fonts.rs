use eframe::egui::{self, FontData, FontDefinitions, FontFamily, FontId};
use std::path::Path;
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FontCategory {
    SansSerif,
    Serif,
    Monospace,
    Display,
}

pub struct StandardFontInfo {
    pub canonical: &'static str,
    pub display_label: &'static str,
    pub aliases: &'static [&'static str],
    pub description: &'static str,
    pub category: FontCategory,
    pub candidate_paths: &'static [&'static str],
    pub bold_candidate_paths: &'static [&'static str],
    pub ttc_bold_face_index: usize,
}

pub const STANDARD_FONTS: &[StandardFontInfo] = &[
    StandardFontInfo {
        canonical: "system-ui",
        display_label: "system-ui (SF Pro / Segoe UI / Roboto)",
        aliases: &[
            "system-ui",
            "sf-pro",
            "sf pro",
            "segoe-ui",
            "segoe ui",
            "roboto",
            "ui-sans-serif",
            "sans-serif",
            "sans",
            "default",
        ],
        description: "Maps to the native host OS font (SF Pro on Apple, Segoe UI on Windows, Roboto on Android) for seamless app interfaces.",
        category: FontCategory::SansSerif,
        candidate_paths: &[
            "/System/Library/Fonts/SFNS.ttf",
            "/System/Library/Fonts/SFCompact.ttf",
            "C:\\Windows\\Fonts\\segoeui.ttf",
            "/usr/share/fonts/truetype/roboto/unhinted/RobotoTTF/Roboto-Regular.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        ],
        bold_candidate_paths: &[
            "/System/Library/Fonts/Supplemental/Arial Bold.ttf",
            "/System/Library/Fonts/Helvetica.ttc",
            "C:\\Windows\\Fonts\\segoeuib.ttf",
            "/usr/share/fonts/truetype/roboto/unhinted/RobotoTTF/Roboto-Bold.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
        ],
        ttc_bold_face_index: 1,
    },
    StandardFontInfo {
        canonical: "arial",
        display_label: "arial",
        aliases: &["arial", "arial-mt", "arial mt"],
        description: "The ultimate high-compatibility, neutral sans-serif workhorse for standard body text.",
        category: FontCategory::SansSerif,
        candidate_paths: &[
            "/System/Library/Fonts/Supplemental/Arial.ttf",
            "/Library/Fonts/Arial.ttf",
            "C:\\Windows\\Fonts\\arial.ttf",
            "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
        ],
        bold_candidate_paths: &[
            "/System/Library/Fonts/Supplemental/Arial Bold.ttf",
            "/Library/Fonts/Arial Bold.ttf",
            "C:\\Windows\\Fonts\\arialbd.ttf",
            "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf",
        ],
        ttc_bold_face_index: 1,
    },
    StandardFontInfo {
        canonical: "helvetica",
        display_label: "helvetica",
        aliases: &["helvetica", "helvetica-neue", "helvetica neue"],
        description: "The premium, clean neo-grotesque standard for modern layout design and crisp headings.",
        category: FontCategory::SansSerif,
        candidate_paths: &[
            "/System/Library/Fonts/Helvetica.ttc",
            "/System/Library/Fonts/HelveticaNeue.ttc",
            "/System/Library/Fonts/Supplemental/Arial.ttf",
            "C:\\Windows\\Fonts\\arial.ttf",
            "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
        ],
        bold_candidate_paths: &[
            "/System/Library/Fonts/Helvetica.ttc",
            "/System/Library/Fonts/Supplemental/Arial Bold.ttf",
            "C:\\Windows\\Fonts\\arialbd.ttf",
            "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf",
        ],
        ttc_bold_face_index: 1,
    },
    StandardFontInfo {
        canonical: "verdana",
        display_label: "verdana",
        aliases: &["verdana"],
        description: "A wide, highly legible sans-serif engineered specifically for reading small text on low-resolution screens.",
        category: FontCategory::SansSerif,
        candidate_paths: &[
            "/System/Library/Fonts/Supplemental/Verdana.ttf",
            "/Library/Fonts/Verdana.ttf",
            "C:\\Windows\\Fonts\\verdana.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        ],
        bold_candidate_paths: &[
            "/System/Library/Fonts/Supplemental/Verdana Bold.ttf",
            "/Library/Fonts/Verdana Bold.ttf",
            "C:\\Windows\\Fonts\\verdanab.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
        ],
        ttc_bold_face_index: 1,
    },
    StandardFontInfo {
        canonical: "georgia",
        display_label: "georgia",
        aliases: &["georgia", "serif", "ui-serif", "palatino"],
        description: "A beautiful, highly legible screen-optimized serif for long-form reading, blogs, and articles.",
        category: FontCategory::Serif,
        candidate_paths: &[
            "/System/Library/Fonts/Supplemental/Georgia.ttf",
            "/Library/Fonts/Georgia.ttf",
            "C:\\Windows\\Fonts\\georgia.ttf",
            "/usr/share/fonts/truetype/liberation/LiberationSerif-Regular.ttf",
        ],
        bold_candidate_paths: &[
            "/System/Library/Fonts/Supplemental/Georgia Bold.ttf",
            "/Library/Fonts/Georgia Bold.ttf",
            "C:\\Windows\\Fonts\\georgiab.ttf",
            "/usr/share/fonts/truetype/liberation/LiberationSerif-Bold.ttf",
        ],
        ttc_bold_face_index: 1,
    },
    StandardFontInfo {
        canonical: "times",
        display_label: "times (Times New Roman)",
        aliases: &["times", "times-new-roman", "times new roman", "timesnewroman"],
        description: "The traditional, compact serif standard for academic, formal, or editorial text layout.",
        category: FontCategory::Serif,
        candidate_paths: &[
            "/System/Library/Fonts/Supplemental/Times New Roman.ttf",
            "/System/Library/Fonts/Times.ttc",
            "C:\\Windows\\Fonts\\times.ttf",
            "/usr/share/fonts/truetype/liberation/LiberationSerif-Regular.ttf",
        ],
        bold_candidate_paths: &[
            "/System/Library/Fonts/Supplemental/Times New Roman Bold.ttf",
            "/System/Library/Fonts/Times.ttc",
            "C:\\Windows\\Fonts\\timesbd.ttf",
            "/usr/share/fonts/truetype/liberation/LiberationSerif-Bold.ttf",
        ],
        ttc_bold_face_index: 1,
    },
    StandardFontInfo {
        canonical: "courier",
        display_label: "courier (Courier New)",
        aliases: &["courier", "courier-new", "courier new", "couriernew"],
        description: "The universal fixed-width monospace font for code blocks, plain text data, and tabular layouts.",
        category: FontCategory::Monospace,
        candidate_paths: &[
            "/System/Library/Fonts/Supplemental/Courier New.ttf",
            "/System/Library/Fonts/Courier.ttc",
            "C:\\Windows\\Fonts\\cour.ttf",
            "/usr/share/fonts/truetype/liberation/LiberationMono-Regular.ttf",
        ],
        bold_candidate_paths: &[
            "/System/Library/Fonts/Supplemental/Courier New Bold.ttf",
            "/System/Library/Fonts/Courier.ttc",
            "C:\\Windows\\Fonts\\courbd.ttf",
            "/usr/share/fonts/truetype/liberation/LiberationMono-Bold.ttf",
        ],
        ttc_bold_face_index: 1,
    },
    StandardFontInfo {
        canonical: "consolas",
        display_label: "consolas / menlo",
        aliases: &[
            "consolas",
            "menlo",
            "consolas / menlo",
            "consolas/menlo",
            "menlo / consolas",
            "consolas-menlo",
            "monospace",
            "ui-monospace",
            "mono",
        ],
        description: "A modernized, highly legible monospace family mapped together to give developers clean, readable code formatting on Windows and Mac respectively.",
        category: FontCategory::Monospace,
        candidate_paths: &[
            "/System/Library/Fonts/Menlo.ttc",
            "/System/Library/Fonts/SFNSMono.ttf",
            "C:\\Windows\\Fonts\\consola.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
        ],
        bold_candidate_paths: &[
            "/System/Library/Fonts/Menlo.ttc",
            "C:\\Windows\\Fonts\\consolab.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSansMono-Bold.ttf",
        ],
        ttc_bold_face_index: 1,
    },
    StandardFontInfo {
        canonical: "trebuchet",
        display_label: "trebuchet (Trebuchet MS)",
        aliases: &["trebuchet", "trebuchet-ms", "trebuchet ms", "trebuchetms"],
        description: "A vibrant sans-serif with distinct geometric personalities, perfect for UI headers and accents.",
        category: FontCategory::SansSerif,
        candidate_paths: &[
            "/System/Library/Fonts/Supplemental/Trebuchet MS.ttf",
            "/Library/Fonts/Trebuchet MS.ttf",
            "C:\\Windows\\Fonts\\trebuc.ttf",
            "/usr/share/fonts/truetype/ubuntu/Ubuntu-R.ttf",
        ],
        bold_candidate_paths: &[
            "/System/Library/Fonts/Supplemental/Trebuchet MS Bold.ttf",
            "/Library/Fonts/Trebuchet MS Bold.ttf",
            "C:\\Windows\\Fonts\\trebucbd.ttf",
            "/usr/share/fonts/truetype/ubuntu/Ubuntu-B.ttf",
        ],
        ttc_bold_face_index: 1,
    },
    StandardFontInfo {
        canonical: "impact",
        display_label: "impact",
        aliases: &["impact", "display"],
        description: "An ultra-bold, condensed display font ideal for high-impact banners, headers, or callouts.",
        category: FontCategory::Display,
        candidate_paths: &[
            "/System/Library/Fonts/Supplemental/Impact.ttf",
            "/Library/Fonts/Impact.ttf",
            "C:\\Windows\\Fonts\\impact.ttf",
            "/System/Library/Fonts/Supplemental/Arial Black.ttf",
        ],
        bold_candidate_paths: &[
            "/System/Library/Fonts/Supplemental/Impact.ttf",
            "/System/Library/Fonts/Supplemental/Arial Black.ttf",
            "C:\\Windows\\Fonts\\impact.ttf",
        ],
        ttc_bold_face_index: 0,
    },
];

/// Unpacks a font face at `face_index` (`0` = Regular, `1` = Bold, etc.) from a TrueType Collection (`.ttc`) buffer
/// into a standalone TrueType/OpenType (`sfnt`) byte buffer.
pub fn unpack_ttc_font_at_index(data: &[u8], face_index: usize) -> Option<Vec<u8>> {
    if data.len() < 16 || &data[0..4] != b"ttcf" {
        return None;
    }
    let num_fonts = u32::from_be_bytes(data[8..12].try_into().ok()?) as usize;
    if num_fonts == 0 {
        return None;
    }
    let idx = face_index.min(num_fonts - 1);
    let offset_pos = 12usize.checked_add(idx.checked_mul(4)?)?;
    if offset_pos.checked_add(4)? > data.len() {
        return None;
    }
    let first_offset = u32::from_be_bytes(data[offset_pos..offset_pos + 4].try_into().ok()?) as usize;
    if first_offset.checked_add(12)? > data.len() {
        return None;
    }
    let num_tables =
        u16::from_be_bytes(data[first_offset + 4..first_offset + 6].try_into().ok()?) as usize;
    let dir_len = 12usize.checked_add(num_tables.checked_mul(16)?)?;
    if first_offset.checked_add(dir_len)? > data.len() {
        return None;
    }

    let mut out = Vec::with_capacity(data.len() / num_fonts.max(1));
    out.extend_from_slice(&data[first_offset..first_offset + dir_len]);

    for i in 0..num_tables {
        while out.len() % 4 != 0 {
            out.push(0);
        }
        let rec_pos = first_offset + 12 + i * 16;
        let orig_offset = u32::from_be_bytes(data[rec_pos + 8..rec_pos + 12].try_into().ok()?) as usize;
        let length = u32::from_be_bytes(data[rec_pos + 12..rec_pos + 16].try_into().ok()?) as usize;
        let end = orig_offset.checked_add(length)?;
        if end > data.len() {
            return None;
        }
        let new_offset = out.len() as u32;
        let out_rec_pos = 12 + i * 16;
        out[out_rec_pos + 8..out_rec_pos + 12].copy_from_slice(&new_offset.to_be_bytes());
        out.extend_from_slice(&data[orig_offset..end]);
    }

    while out.len() % 4 != 0 {
        out.push(0);
    }
    Some(out)
}

pub fn unpack_ttc_first_font(data: &[u8]) -> Option<Vec<u8>> {
    unpack_ttc_font_at_index(data, 0)
}

fn load_font_bytes_with_ttc_index(candidate_paths: &[&str], ttc_index: usize) -> Option<Vec<u8>> {
    for path_str in candidate_paths {
        let p = Path::new(path_str);
        if p.exists() {
            if let Ok(raw) = std::fs::read(p) {
                if raw.starts_with(b"ttcf") {
                    if let Some(unpacked) = unpack_ttc_font_at_index(&raw, ttc_index) {
                        return Some(unpacked);
                    }
                } else if raw.len() > 12 {
                    return Some(raw);
                }
            }
        }
    }
    None
}

fn load_font_bytes(candidate_paths: &[&str]) -> Option<Vec<u8>> {
    load_font_bytes_with_ttc_index(candidate_paths, 0)
}

/// Normalizes any SML or CSS font-family string (e.g. `"consolas / menlo"`,
/// `"Georgia, serif"`, `"Trebuchet MS"`) to one of the 10 canonical SML font names.
pub fn normalize_font_name(raw: &str) -> &'static str {
    let first = raw
        .trim()
        .trim_matches('"')
        .trim_matches('\'');

    let lowered = first.to_ascii_lowercase();
    // Check full string first (handles `"consolas / menlo"` before comma/slash splitting)
    for spec in STANDARD_FONTS {
        if spec.aliases.iter().any(|a| *a == lowered) {
            return spec.canonical;
        }
    }

    // Check comma-separated CSS font stack entries (`"Helvetica Neue, Arial, sans-serif"`)
    for token in lowered.split(',') {
        let t = token.trim().trim_matches('"').trim_matches('\'');
        for spec in STANDARD_FONTS {
            if spec.aliases.iter().any(|a| *a == t) {
                return spec.canonical;
            }
        }
        // Prefix fallback for variants like "arial bold" or "trebuchet ms"
        for spec in STANDARD_FONTS {
            if t.starts_with(spec.canonical) {
                return spec.canonical;
            }
        }
    }

    "system-ui"
}

/// International CJK fallback font candidates (Simplified Chinese, Japanese, Korean)
/// appended after Latin fonts so all 12+ UI languages render without missing-glyph boxes.
const INTL_FALLBACK_FONTS: &[(&str, &[&str])] = &[
    (
        "intl_cjk_sc",
        &[
            "/System/Library/Fonts/Hiragino Sans GB.ttc",
            "/System/Library/Fonts/STHeiti Medium.ttc",
            "/System/Library/Fonts/STHeiti Light.ttc",
            "C:\\Windows\\Fonts\\msyh.ttc",
            "C:\\Windows\\Fonts\\simhei.ttf",
            "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
            "/usr/share/fonts/truetype/noto/NotoSansCJK-Regular.ttc",
        ],
    ),
    (
        "intl_cjk_jp",
        &[
            "/System/Library/Fonts/ヒラギノ角ゴシック W3.ttc",
            "/System/Library/Fonts/Hiragino Sans GB.ttc",
            "C:\\Windows\\Fonts\\yugothm.ttc",
            "C:\\Windows\\Fonts\\meiryo.ttc",
            "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
        ],
    ),
    (
        "intl_cjk_kr",
        &[
            "/System/Library/Fonts/AppleSDGothicNeo.ttc",
            "C:\\Windows\\Fonts\\malgun.ttf",
            "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
        ],
    ),
    (
        "intl_devanagari",
        &[
            "/System/Library/Fonts/Kohinoor.ttc",
            "/System/Library/Fonts/SFIndia.ttc",
            "C:\\Windows\\Fonts\\Nirmala.ttf",
            "/usr/share/fonts/truetype/noto/NotoSansDevanagari-Regular.ttf",
        ],
    ),
    (
        "intl_bengali",
        &[
            "/System/Library/Fonts/KohinoorBangla.ttc",
            "C:\\Windows\\Fonts\\Nirmala.ttf",
            "/usr/share/fonts/truetype/noto/NotoSansBengali-Regular.ttf",
        ],
    ),
    (
        "intl_arabic_urdu",
        &[
            "/System/Library/Fonts/GeezaPro.ttc",
            "/System/Library/Fonts/ArialHB.ttc",
            "C:\\Windows\\Fonts\\tahoma.ttf",
            "C:\\Windows\\Fonts\\segoeui.ttf",
            "/usr/share/fonts/truetype/noto/NotoSansArabic-Regular.ttf",
        ],
    ),
    (
        "intl_telugu",
        &[
            "/System/Library/Fonts/KohinoorTelugu.ttc",
            "C:\\Windows\\Fonts\\Nirmala.ttf",
            "/usr/share/fonts/truetype/noto/NotoSansTelugu-Regular.ttf",
        ],
    ),
    (
        "intl_gujarati",
        &[
            "/System/Library/Fonts/KohinoorGujarati.ttc",
            "C:\\Windows\\Fonts\\Nirmala.ttf",
            "/usr/share/fonts/truetype/noto/NotoSansGujarati-Regular.ttf",
        ],
    ),
    (
        "intl_kannada",
        &[
            "/System/Library/Fonts/NotoSansKannada.ttc",
            "C:\\Windows\\Fonts\\Nirmala.ttf",
            "/usr/share/fonts/truetype/noto/NotoSansKannada-Regular.ttf",
        ],
    ),
    (
        "intl_gurmukhi",
        &[
            "/System/Library/Fonts/MuktaMahee.ttc",
            "C:\\Windows\\Fonts\\Nirmala.ttf",
            "/usr/share/fonts/truetype/noto/NotoSansGurmukhi-Regular.ttf",
        ],
    ),
    (
        "intl_thai",
        &[
            "/System/Library/Fonts/ThonburiUI.ttc",
            "C:\\Windows\\Fonts\\LeelawUI.ttf",
            "/usr/share/fonts/truetype/noto/NotoSansThai-Regular.ttf",
        ],
    ),
    (
        "intl_tamil_malayalam",
        &[
            "/System/Library/Fonts/Supplemental/Tamil Sangam MN.ttc",
            "/System/Library/Fonts/Supplemental/Malayalam Sangam MN.ttc",
            "C:\\Windows\\Fonts\\Nirmala.ttf",
            "/usr/share/fonts/truetype/noto/NotoSansTamil-Regular.ttf",
        ],
    ),
];

/// Registers all 10 standard SML fonts into `egui::Context` with fallback glyph chains
/// so symbols, emojis, and non-Latin glyphs continue to work cleanly.
pub fn install_standard_fonts(ctx: &egui::Context) -> Vec<String> {
    let mut defs = FontDefinitions::default();
    let mut intl_fallback_keys: Vec<String> = Vec::new();
    for (key, candidates) in INTL_FALLBACK_FONTS {
        if let Some(bytes) = load_font_bytes(candidates) {
            let data_key = format!("sml_font_{}", key);
            defs.font_data
                .insert(data_key.clone(), FontData::from_owned(bytes));
            intl_fallback_keys.push(data_key);
        }
    }

    // Append CJK/international fallbacks to default Proportional & Monospace chains
    if let Some(prop) = defs.families.get_mut(&FontFamily::Proportional) {
        for k in &intl_fallback_keys {
            if !prop.contains(k) {
                prop.push(k.clone());
            }
        }
    }
    if let Some(mono) = defs.families.get_mut(&FontFamily::Monospace) {
        for k in &intl_fallback_keys {
            if !mono.contains(k) {
                mono.push(k.clone());
            }
        }
    }

    let default_prop: Vec<String> = defs
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    let default_mono: Vec<String> = defs
        .families
        .get(&FontFamily::Monospace)
        .cloned()
        .unwrap_or_default();

    let mut loaded_names = Vec::new();

    for spec in STANDARD_FONTS {
        let family_key = FontFamily::Name(Arc::from(spec.canonical));
        let mut chain = Vec::new();
        let regular_bytes = load_font_bytes(spec.candidate_paths);

        if let Some(bytes) = regular_bytes.clone() {
            let data_key = format!("sml_font_{}", spec.canonical);
            defs.font_data
                .insert(data_key.clone(), FontData::from_owned(bytes));
            chain.push(data_key.clone());
            loaded_names.push(spec.canonical.to_string());

            // Also make `system-ui` and `consolas` enhance Proportional/Monospace defaults
            if spec.canonical == "system-ui" {
                if let Some(prop) = defs.families.get_mut(&FontFamily::Proportional) {
                    prop.insert(0, data_key);
                }
            } else if spec.canonical == "consolas" {
                if let Some(mono) = defs.families.get_mut(&FontFamily::Monospace) {
                    mono.insert(0, data_key);
                }
            }
        }

        // Append built-in egui proportional/monospace + emoji fallbacks
        let fallback_source = match spec.category {
            FontCategory::Monospace => &default_mono,
            _ => &default_prop,
        };
        for fb in fallback_source {
            if !chain.contains(fb) {
                chain.push(fb.clone());
            }
        }

        defs.families.insert(family_key, chain);

        // Register corresponding bold family (`<canonical>-bold`)
        let bold_family_name = format!("{}-bold", spec.canonical);
        let bold_family_key = FontFamily::Name(Arc::from(bold_family_name.as_str()));
        let mut bold_chain = Vec::new();
        let bold_bytes = load_font_bytes_with_ttc_index(
            spec.bold_candidate_paths,
            spec.ttc_bold_face_index,
        )
        .or(regular_bytes);

        if let Some(bytes) = bold_bytes {
            let bold_data_key = format!("sml_font_{}_bold", spec.canonical);
            defs.font_data
                .insert(bold_data_key.clone(), FontData::from_owned(bytes));
            bold_chain.push(bold_data_key);
        }
        for fb in fallback_source {
            if !bold_chain.contains(fb) {
                bold_chain.push(fb.clone());
            }
        }
        defs.families.insert(bold_family_key, bold_chain);
    }

    ctx.set_fonts(defs);
    loaded_names
}

pub fn resolve_font_family(name: &str) -> FontFamily {
    resolve_font_family_with_weight(name, false)
}

pub fn resolve_font_family_with_weight(name: &str, bold: bool) -> FontFamily {
    let canonical = normalize_font_name(name);
    if bold {
        let bold_name = format!("{}-bold", canonical);
        FontFamily::Name(Arc::from(bold_name.as_str()))
    } else {
        FontFamily::Name(Arc::from(canonical))
    }
}

pub fn resolve_font_id(name: &str, size: f32) -> FontId {
    resolve_font_id_with_weight(name, size, false)
}

pub fn resolve_font_id_with_weight(name: &str, size: f32, bold: bool) -> FontId {
    FontId::new(size, resolve_font_family_with_weight(name, bold))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_font_normalization_and_loading() {
        assert_eq!(normalize_font_name("system-ui"), "system-ui");
        assert_eq!(normalize_font_name("Arial"), "arial");
        assert_eq!(normalize_font_name("Helvetica"), "helvetica");
        assert_eq!(normalize_font_name("Verdana"), "verdana");
        assert_eq!(normalize_font_name("Georgia"), "georgia");
        assert_eq!(normalize_font_name("Times New Roman"), "times");
        assert_eq!(normalize_font_name("Courier"), "courier");
        assert_eq!(normalize_font_name("consolas / menlo"), "consolas");
        assert_eq!(normalize_font_name("menlo"), "consolas");
        assert_eq!(normalize_font_name("consolas"), "consolas");
        assert_eq!(normalize_font_name("Trebuchet"), "trebuchet");
        assert_eq!(normalize_font_name("Impact"), "impact");

        // Verify all 10 standard fonts load valid font bytes on host OS
        for spec in STANDARD_FONTS {
            let bytes = load_font_bytes(spec.candidate_paths);
            assert!(
                bytes.is_some(),
                "Expected font '{}' to load from host system paths",
                spec.canonical
            );
            let b = bytes.unwrap();
            assert!(!b.starts_with(b"ttcf"), "TTC should be unpacked to sfnt");
        }
    }
}
