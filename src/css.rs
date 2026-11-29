use eframe::egui::Color32;
use std::collections::HashMap;

const VIEWPORT_WIDTH_PX: f32 = 1280.0_f32;
const VIEWPORT_HEIGHT_PX: f32 = 820.0_f32;

/// Complete W3C / W3Schools CSS Color Level 4 parser:
/// Supports `#RGB`, `#RGBA`, `#RRGGBB`, `#RRGGBBAA`, `rgb(...)`, `rgba(...)` (both comma and
/// modern space/`/` syntax), `hsl(...)`, `hsla(...)`, `transparent`, and all 148 CSS named colors.
pub fn parse_css_color(raw: &str) -> Option<Color32> {
    let s = raw
        .trim()
        .trim_matches('"')
        .trim_matches('\'')
        .trim_end_matches("!important")
        .trim();
    if s.is_empty() {
        return None;
    }
    let lower = s.to_ascii_lowercase();
    if matches!(
        lower.as_str(),
        "none" | "initial" | "inherit" | "unset" | "revert" | "auto" | "currentcolor"
    ) {
        return None;
    }
    if lower == "transparent" {
        return Some(Color32::TRANSPARENT);
    }

    if let Some(hex) = lower.strip_prefix('#') {
        match hex.len() {
            3 => {
                let r = u8::from_str_radix(&hex[0..1], 16).ok()? * 17;
                let g = u8::from_str_radix(&hex[1..2], 16).ok()? * 17;
                let b = u8::from_str_radix(&hex[2..3], 16).ok()? * 17;
                return Some(Color32::from_rgb(r, g, b));
            }
            4 => {
                let r = u8::from_str_radix(&hex[0..1], 16).ok()? * 17;
                let g = u8::from_str_radix(&hex[1..2], 16).ok()? * 17;
                let b = u8::from_str_radix(&hex[2..3], 16).ok()? * 17;
                let a = u8::from_str_radix(&hex[3..4], 16).ok()? * 17;
                return Some(Color32::from_rgba_unmultiplied(r, g, b, a));
            }
            6 => {
                let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
                let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
                let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
                return Some(Color32::from_rgb(r, g, b));
            }
            8 => {
                let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
                let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
                let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
                let a = u8::from_str_radix(&hex[6..8], 16).ok()?;
                return Some(Color32::from_rgba_unmultiplied(r, g, b, a));
            }
            _ => return None,
        }
    }

    if let Some(inner) = lower
        .strip_prefix("rgba(")
        .or_else(|| lower.strip_prefix("rgb("))
        .and_then(|r| r.strip_suffix(')'))
    {
        return parse_rgb_inner(inner);
    }

    if let Some(inner) = lower
        .strip_prefix("hsla(")
        .or_else(|| lower.strip_prefix("hsl("))
        .and_then(|r| r.strip_suffix(')'))
    {
        return parse_hsl_inner(inner);
    }

    named_css_color(&lower)
}

fn parse_alpha_token(tok: &str) -> u8 {
    let t = tok.trim();
    if let Some(pct) = t.strip_suffix('%') {
        let p = pct.trim().parse::<f32>().unwrap_or(100.0_f32).clamp(0.0_f32, 100.0_f32);
        return ((p / 100.0_f32) * 255.0_f32).round() as u8;
    }
    if let Ok(v) = t.parse::<f32>() {
        if v <= 1.0_f32 {
            return (v.clamp(0.0_f32, 1.0_f32) * 255.0_f32).round() as u8;
        }
        return v.clamp(0.0_f32, 255.0_f32).round() as u8;
    }
    255
}

fn parse_channel_u8(tok: &str) -> Option<u8> {
    let t = tok.trim();
    if let Some(pct) = t.strip_suffix('%') {
        let p = pct.trim().parse::<f32>().ok()?.clamp(0.0_f32, 100.0_f32);
        return Some(((p / 100.0_f32) * 255.0_f32).round() as u8);
    }
    let v = t.parse::<f32>().ok()?.clamp(0.0_f32, 255.0_f32);
    Some(v.round() as u8)
}

fn parse_rgb_inner(inner: &str) -> Option<Color32> {
    if inner.contains(',') {
        let parts: Vec<&str> = inner.split(',').map(|p| p.trim()).collect();
        if parts.len() >= 3 {
            let r = parse_channel_u8(parts[0])?;
            let g = parse_channel_u8(parts[1])?;
            let b = parse_channel_u8(parts[2])?;
            let a = if parts.len() >= 4 {
                parse_alpha_token(parts[3])
            } else {
                255
            };
            return Some(Color32::from_rgba_unmultiplied(r, g, b, a));
        }
        return None;
    }

    // Modern CSS Color 4 syntax: `rgb(26 115 232 / 80%)`
    let (rgb_part, alpha_part) = match inner.split_once('/') {
        Some((l, r)) => (l.trim(), Some(r.trim())),
        None => (inner.trim(), None),
    };
    let chans: Vec<&str> = rgb_part.split_whitespace().collect();
    if chans.len() >= 3 {
        let r = parse_channel_u8(chans[0])?;
        let g = parse_channel_u8(chans[1])?;
        let b = parse_channel_u8(chans[2])?;
        let a = alpha_part
            .or_else(|| chans.get(3).copied())
            .map(parse_alpha_token)
            .unwrap_or(255);
        return Some(Color32::from_rgba_unmultiplied(r, g, b, a));
    }
    None
}

fn parse_hue_deg(tok: &str) -> Option<f32> {
    let t = tok.trim();
    let val = if let Some(d) = t.strip_suffix("deg") {
        d.trim().parse::<f32>().ok()?
    } else if let Some(rad) = t.strip_suffix("rad") {
        rad.trim().parse::<f32>().ok()? * (180.0_f32 / std::f32::consts::PI)
    } else if let Some(turn) = t.strip_suffix("turn") {
        turn.trim().parse::<f32>().ok()? * 360.0_f32
    } else if let Some(grad) = t.strip_suffix("grad") {
        grad.trim().parse::<f32>().ok()? * 0.9_f32
    } else {
        t.parse::<f32>().ok()?
    };
    Some(val.rem_euclid(360.0_f32))
}

fn parse_hsl_inner(inner: &str) -> Option<Color32> {
    let (hsl_part, alpha_opt) = if inner.contains(',') {
        let parts: Vec<&str> = inner.split(',').map(|p| p.trim()).collect();
        if parts.len() < 3 {
            return None;
        }
        let a = parts.get(3).copied();
        (vec![parts[0], parts[1], parts[2]], a)
    } else {
        let (l, r) = match inner.split_once('/') {
            Some((l, r)) => (l.trim(), Some(r.trim())),
            None => (inner.trim(), None),
        };
        let toks: Vec<&str> = l.split_whitespace().collect();
        if toks.len() < 3 {
            return None;
        }
        let a = r.or_else(|| toks.get(3).copied());
        (vec![toks[0], toks[1], toks[2]], a)
    };

    let h = parse_hue_deg(hsl_part[0])?;
    let s = hsl_part[1]
        .trim()
        .strip_suffix('%')
        .unwrap_or(hsl_part[1].trim())
        .parse::<f32>()
        .ok()?
        .clamp(0.0_f32, 100.0_f32)
        / 100.0_f32;
    let l = hsl_part[2]
        .trim()
        .strip_suffix('%')
        .unwrap_or(hsl_part[2].trim())
        .parse::<f32>()
        .ok()?
        .clamp(0.0_f32, 100.0_f32)
        / 100.0_f32;
    let a = alpha_opt.map(parse_alpha_token).unwrap_or(255);

    let c = (1.0_f32 - (2.0_f32 * l - 1.0_f32).abs()) * s;
    let x = c * (1.0_f32 - ((h / 60.0_f32) % 2.0_f32 - 1.0_f32).abs());
    let m = l - c * 0.5_f32;
    let (r1, g1, b1) = if h < 60.0_f32 {
        (c, x, 0.0_f32)
    } else if h < 120.0_f32 {
        (x, c, 0.0_f32)
    } else if h < 180.0_f32 {
        (0.0_f32, c, x)
    } else if h < 240.0_f32 {
        (0.0_f32, x, c)
    } else if h < 300.0_f32 {
        (x, 0.0_f32, c)
    } else {
        (c, 0.0_f32, x)
    };

    let r = ((r1 + m) * 255.0_f32).round().clamp(0.0_f32, 255.0_f32) as u8;
    let g = ((g1 + m) * 255.0_f32).round().clamp(0.0_f32, 255.0_f32) as u8;
    let b = ((b1 + m) * 255.0_f32).round().clamp(0.0_f32, 255.0_f32) as u8;
    Some(Color32::from_rgba_unmultiplied(r, g, b, a))
}

fn named_css_color(lower: &str) -> Option<Color32> {
    let (r, g, b) = match lower {
        // SML custom aliases
        "amber" => (212, 175, 55),
        "emerald" => (34, 197, 94),
        "royal" => (59, 130, 246),
        "cream" => (250, 247, 238),
        // Standard 148 W3C / W3Schools CSS Named Colors
        "aliceblue" => (240, 248, 255),
        "antiquewhite" => (250, 235, 215),
        "aqua" | "cyan" => (0, 255, 255),
        "aquamarine" => (127, 255, 212),
        "azure" => (240, 255, 255),
        "beige" => (245, 245, 220),
        "bisque" => (255, 228, 196),
        "black" => (0, 0, 0),
        "blanchedalmond" => (255, 235, 205),
        "blue" => (0, 0, 255),
        "blueviolet" => (138, 43, 226),
        "brown" => (165, 42, 42),
        "burlywood" => (222, 184, 135),
        "cadetblue" => (95, 158, 160),
        "chartreuse" => (127, 255, 0),
        "chocolate" => (210, 105, 30),
        "coral" => (255, 127, 80),
        "cornflowerblue" => (100, 149, 237),
        "cornsilk" => (255, 248, 220),
        "crimson" => (220, 20, 60),
        "darkblue" => (0, 0, 139),
        "darkcyan" => (0, 139, 139),
        "darkgoldenrod" => (184, 134, 11),
        "darkgray" | "darkgrey" => (169, 169, 169),
        "darkgreen" => (0, 100, 0),
        "darkkhaki" => (189, 183, 107),
        "darkmagenta" => (139, 0, 139),
        "darkolivegreen" => (85, 107, 47),
        "darkorange" => (255, 140, 0),
        "darkorchid" => (153, 50, 204),
        "darkred" => (139, 0, 0),
        "darksalmon" => (233, 150, 122),
        "darkseagreen" => (143, 188, 143),
        "darkslateblue" => (72, 61, 139),
        "darkslategray" | "darkslategrey" => (47, 79, 79),
        "darkturquoise" => (0, 206, 209),
        "darkviolet" => (148, 0, 211),
        "deeppink" => (255, 20, 147),
        "deepskyblue" => (0, 191, 255),
        "dimgray" | "dimgrey" => (105, 105, 105),
        "dodgerblue" => (30, 144, 255),
        "firebrick" => (178, 34, 34),
        "floralwhite" => (255, 250, 240),
        "forestgreen" => (34, 139, 34),
        "fuchsia" | "magenta" => (255, 0, 255),
        "gainsboro" => (220, 220, 220),
        "ghostwhite" => (248, 248, 255),
        "gold" => (255, 215, 0),
        "goldenrod" => (218, 165, 32),
        "gray" | "grey" => (128, 128, 128),
        "green" => (0, 128, 0),
        "greenyellow" => (173, 255, 47),
        "honeydew" => (240, 255, 240),
        "hotpink" => (255, 105, 180),
        "indianred" => (205, 92, 92),
        "indigo" => (75, 0, 130),
        "ivory" => (255, 255, 240),
        "khaki" => (240, 230, 140),
        "lavender" => (230, 230, 250),
        "lavenderblush" => (255, 240, 245),
        "lawngreen" => (124, 252, 0),
        "lemonchiffon" => (255, 250, 205),
        "lightblue" => (173, 216, 230),
        "lightcoral" => (240, 128, 128),
        "lightcyan" => (224, 255, 255),
        "lightgoldenrodyellow" => (250, 250, 210),
        "lightgray" | "lightgrey" => (211, 211, 211),
        "lightgreen" => (144, 238, 144),
        "lightpink" => (255, 182, 193),
        "lightsalmon" => (255, 160, 122),
        "lightseagreen" => (32, 178, 170),
        "lightskyblue" => (135, 206, 250),
        "lightslategray" | "lightslategrey" => (119, 136, 153),
        "lightsteelblue" => (176, 196, 222),
        "lightyellow" => (255, 255, 224),
        "lime" => (0, 255, 0),
        "limegreen" => (50, 205, 50),
        "linen" => (250, 240, 230),
        "maroon" => (128, 0, 0),
        "mediumaquamarine" => (102, 205, 170),
        "mediumblue" => (0, 0, 205),
        "mediumorchid" => (186, 85, 211),
        "mediumpurple" => (147, 112, 219),
        "mediumseagreen" => (60, 179, 113),
        "mediumslateblue" => (123, 104, 238),
        "mediumspringgreen" => (0, 250, 154),
        "mediumturquoise" => (72, 209, 204),
        "mediumvioletred" => (199, 21, 133),
        "midnightblue" => (25, 25, 112),
        "mintcream" => (245, 255, 250),
        "mistyrose" => (255, 228, 225),
        "moccasin" => (255, 228, 181),
        "navajowhite" => (255, 222, 173),
        "navy" => (0, 0, 128),
        "oldlace" => (253, 245, 230),
        "olive" => (128, 128, 0),
        "olivedrab" => (107, 142, 35),
        "orange" => (255, 165, 0),
        "orangered" => (255, 69, 0),
        "orchid" => (218, 112, 214),
        "palegoldenrod" => (238, 232, 170),
        "palegreen" => (152, 251, 152),
        "paleturquoise" => (175, 238, 238),
        "palevioletred" => (219, 112, 147),
        "papayawhip" => (255, 239, 213),
        "peachpuff" => (255, 218, 185),
        "peru" => (205, 133, 63),
        "pink" => (255, 192, 203),
        "plum" => (221, 160, 221),
        "powderblue" => (176, 224, 230),
        "purple" => (128, 0, 128),
        "rebeccapurple" => (102, 51, 153),
        "red" => (255, 0, 0),
        "rosybrown" => (188, 143, 143),
        "royalblue" => (65, 105, 225),
        "saddlebrown" => (139, 69, 19),
        "salmon" => (250, 128, 114),
        "sandybrown" => (244, 164, 96),
        "seagreen" => (46, 139, 87),
        "seashell" => (255, 245, 238),
        "sienna" => (160, 82, 45),
        "silver" => (192, 192, 192),
        "skyblue" => (135, 206, 235),
        "slateblue" => (106, 90, 205),
        "slategray" | "slategrey" => (112, 128, 144),
        "snow" => (255, 250, 250),
        "springgreen" => (0, 255, 127),
        "steelblue" => (70, 130, 180),
        "tan" => (210, 180, 140),
        "teal" => (0, 128, 128),
        "thistle" => (216, 191, 216),
        "tomato" => (255, 99, 71),
        "turquoise" => (64, 224, 208),
        "violet" => (238, 130, 238),
        "wheat" => (245, 222, 179),
        "white" => (255, 255, 255),
        "whitesmoke" => (245, 245, 245),
        "yellow" => (255, 255, 0),
        "yellowgreen" => (154, 205, 50),
        _ => return None,
    };
    Some(Color32::from_rgb(r, g, b))
}

pub fn color_to_css_string(c: Color32) -> String {
    if c.a() == 255 {
        format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b())
    } else {
        format!(
            "rgba({}, {}, {}, {:.2})",
            c.r(),
            c.g(),
            c.b(),
            (c.a() as f32) / 255.0_f32
        )
    }
}

/// Extracts up to two color stops (primary fill + optional gradient end stop) from any CSS
/// `background` / `background-color` / `linear-gradient(...)` / `radial-gradient(...)` value.
pub fn extract_css_colors(raw: &str) -> (Option<Color32>, Option<Color32>) {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.eq_ignore_ascii_case("transparent")
        || trimmed.eq_ignore_ascii_case("none")
    {
        return (None, None);
    }
    if let Some(direct) = parse_css_color(trimmed) {
        if direct != Color32::TRANSPARENT {
            return (Some(direct), None);
        }
        return (None, None);
    }

    // Strip any `url(...)` segment before scanning color tokens so hex digits in URLs never false-match!
    let without_urls = strip_url_functions(trimmed);
    let mut found = Vec::new();
    let bytes = without_urls.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        let rest = &without_urls[i..];
        let lower_prefix: String = rest.chars().take(6).collect::<String>().to_ascii_lowercase();
        if lower_prefix.starts_with("rgb(")
            || lower_prefix.starts_with("rgba(")
            || lower_prefix.starts_with("hsl(")
            || lower_prefix.starts_with("hsla(")
        {
            if let Some(end_p) = find_matching_paren(rest) {
                let fn_slice = &rest[..=end_p];
                if let Some(c) = parse_css_color(fn_slice) {
                    if c != Color32::TRANSPARENT {
                        found.push(c);
                    }
                }
                i += end_p + 1;
                continue;
            }
        }
        if bytes[i] == b'#' {
            let start = i;
            i += 1;
            while i < bytes.len() && bytes[i].is_ascii_hexdigit() {
                i += 1;
            }
            if let Some(c) = parse_css_color(&without_urls[start..i]) {
                if c != Color32::TRANSPARENT {
                    found.push(c);
                }
            }
            continue;
        }
        if bytes[i].is_ascii_alphabetic() {
            let start = i;
            while i < bytes.len() && (bytes[i].is_ascii_alphabetic() || bytes[i] == b'-') {
                i += 1;
            }
            let word = &without_urls[start..i];
            if i < bytes.len() && bytes[i] == b'(' {
                // Function name like `linear-gradient(` — step inside `(` to scan stops!
                i += 1;
                continue;
            }
            if let Some(c) = named_css_color(&word.to_ascii_lowercase()) {
                found.push(c);
            }
            continue;
        }
        i += 1;
    }

    let first = found.first().copied();
    let second = if found.len() >= 2 {
        found.last().copied().filter(|last| Some(*last) != first)
    } else {
        None
    };
    (first, second)
}

fn strip_url_functions(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut i = 0usize;
    let bytes = s.as_bytes();
    while i < bytes.len() {
        if s[i..].len() >= 4 && s[i..i + 4].eq_ignore_ascii_case("url(") {
            if let Some(end_p) = find_matching_paren(&s[i..]) {
                i += end_p + 1;
                out.push(' ');
                continue;
            }
        }
        let ch = s[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn find_matching_paren(s: &str) -> Option<usize> {
    let open = s.find('(')?;
    let mut depth = 0i32;
    let mut in_q: Option<char> = None;
    for (off, ch) in s[open..].char_indices() {
        if let Some(q) = in_q {
            if ch == q {
                in_q = None;
            }
            continue;
        }
        if ch == '"' || ch == '\'' {
            in_q = Some(ch);
            continue;
        }
        if ch == '(' {
            depth += 1;
        } else if ch == ')' {
            depth -= 1;
            if depth == 0 {
                return Some(open + off);
            }
        }
    }
    None
}

/// Evaluates CSS lengths (`px`, `pt`, `rem`, `em`, `vw`, `vh`, `%`, `calc(...)`, `clamp(...)`,
/// `min(...)`, `max(...)`) into pixels.
pub fn parse_css_px(raw: &str, base_font_px: f32, container_px: f32) -> Option<f32> {
    let s = raw
        .trim()
        .trim_matches('"')
        .trim_matches('\'')
        .trim_end_matches("!important")
        .trim()
        .to_ascii_lowercase();
    if s.is_empty() || matches!(s.as_str(), "auto" | "none" | "normal" | "inherit" | "initial") {
        return None;
    }

    if let Some(inner) = s.strip_prefix("calc(").and_then(|r| r.strip_suffix(')')) {
        return eval_calc_expr(inner, base_font_px, container_px);
    }
    if let Some(inner) = s.strip_prefix("clamp(").and_then(|r| r.strip_suffix(')')) {
        let args = split_top_level_commas(inner);
        if args.len() == 3 {
            let min_v = parse_css_px(args[0], base_font_px, container_px)?;
            let pref_v = parse_css_px(args[1], base_font_px, container_px).unwrap_or(min_v);
            let max_v = parse_css_px(args[2], base_font_px, container_px).unwrap_or(pref_v);
            return Some(pref_v.clamp(min_v, max_v.max(min_v)));
        }
    }
    if let Some(inner) = s.strip_prefix("min(").and_then(|r| r.strip_suffix(')')) {
        let vals: Vec<f32> = split_top_level_commas(inner)
            .into_iter()
            .filter_map(|a| parse_css_px(a, base_font_px, container_px))
            .collect();
        return vals.into_iter().reduce(f32::min);
    }
    if let Some(inner) = s.strip_prefix("max(").and_then(|r| r.strip_suffix(')')) {
        let vals: Vec<f32> = split_top_level_commas(inner)
            .into_iter()
            .filter_map(|a| parse_css_px(a, base_font_px, container_px))
            .collect();
        return vals.into_iter().reduce(f32::max);
    }

    // Named CSS font-size keywords
    match s.as_str() {
        "xx-small" => return Some(10.0_f32),
        "x-small" => return Some(11.0_f32),
        "small" | "smaller" => return Some((base_font_px * 0.86_f32).max(11.0_f32)),
        "medium" => return Some(16.0_f32),
        "large" | "larger" => return Some(18.0_f32),
        "x-large" => return Some(24.0_f32),
        "xx-large" => return Some(32.0_f32),
        "xxx-large" => return Some(44.0_f32),
        "thin" => return Some(1.0_f32),
        "thick" => return Some(4.0_f32),
        _ => {}
    }

    if let Some(v) = s.strip_suffix("rem") {
        return v.trim().parse::<f32>().ok().map(|n| n * 16.0_f32);
    }
    if let Some(v) = s.strip_suffix("em") {
        return v.trim().parse::<f32>().ok().map(|n| n * base_font_px);
    }
    if let Some(v) = s.strip_suffix("vw") {
        return v
            .trim()
            .parse::<f32>()
            .ok()
            .map(|n| n * (VIEWPORT_WIDTH_PX / 100.0_f32));
    }
    if let Some(v) = s.strip_suffix("vh") {
        return v
            .trim()
            .parse::<f32>()
            .ok()
            .map(|n| n * (VIEWPORT_HEIGHT_PX / 100.0_f32));
    }
    if let Some(v) = s.strip_suffix("vmin") {
        return v
            .trim()
            .parse::<f32>()
            .ok()
            .map(|n| n * (VIEWPORT_HEIGHT_PX / 100.0_f32));
    }
    if let Some(v) = s.strip_suffix("vmax") {
        return v
            .trim()
            .parse::<f32>()
            .ok()
            .map(|n| n * (VIEWPORT_WIDTH_PX / 100.0_f32));
    }
    if let Some(v) = s.strip_suffix("px") {
        return v.trim().parse::<f32>().ok();
    }
    if let Some(v) = s.strip_suffix("pt") {
        return v.trim().parse::<f32>().ok().map(|n| n * (96.0_f32 / 72.0_f32));
    }
    if let Some(v) = s.strip_suffix("pc") {
        return v.trim().parse::<f32>().ok().map(|n| n * 16.0_f32);
    }
    if let Some(v) = s.strip_suffix("in") {
        return v.trim().parse::<f32>().ok().map(|n| n * 96.0_f32);
    }
    if let Some(v) = s.strip_suffix("cm") {
        return v.trim().parse::<f32>().ok().map(|n| n * 37.795_f32);
    }
    if let Some(v) = s.strip_suffix("mm") {
        return v.trim().parse::<f32>().ok().map(|n| n * 3.7795_f32);
    }
    if let Some(v) = s.strip_suffix("ch") {
        return v.trim().parse::<f32>().ok().map(|n| n * base_font_px * 0.55_f32);
    }
    if let Some(v) = s.strip_suffix('%') {
        return v
            .trim()
            .parse::<f32>()
            .ok()
            .map(|n| (n / 100.0_f32) * container_px);
    }
    s.parse::<f32>().ok()
}

fn eval_calc_expr(expr: &str, base_font_px: f32, container_px: f32) -> Option<f32> {
    // Support `+` and `-` separated terms (e.g. `100% - 32px`, `1rem + 8px`, `50% - 12px`)
    let spaced = expr.replace(" + ", "\x01+").replace(" - ", "\x01-");
    let mut total = 0.0_f32;
    let mut any = false;
    for part in spaced.split('\x01') {
        let p = part.trim();
        if p.is_empty() {
            continue;
        }
        let (sign, term) = if let Some(rest) = p.strip_prefix('-') {
            (-1.0_f32, rest.trim())
        } else if let Some(rest) = p.strip_prefix('+') {
            (1.0_f32, rest.trim())
        } else {
            (1.0_f32, p)
        };
        if let Some((l, r)) = term.split_once('*') {
            let lv = parse_css_px(l, base_font_px, container_px)?;
            let rv = parse_css_px(r, base_font_px, container_px)?;
            total += sign * lv * rv;
            any = true;
        } else if let Some((l, r)) = term.split_once('/') {
            let lv = parse_css_px(l, base_font_px, container_px)?;
            let rv = r.trim().parse::<f32>().ok().filter(|v| *v != 0.0_f32)?;
            total += sign * (lv / rv);
            any = true;
        } else if let Some(v) = parse_css_px(term, base_font_px, container_px) {
            total += sign * v;
            any = true;
        }
    }
    if any { Some(total) } else { None }
}

fn split_top_level_commas(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut in_q: Option<char> = None;
    let mut start = 0usize;
    for (idx, ch) in s.char_indices() {
        if let Some(q) = in_q {
            if ch == q {
                in_q = None;
            }
            continue;
        }
        match ch {
            '"' | '\'' => in_q = Some(ch),
            '(' | '[' => depth += 1,
            ')' | ']' => depth = (depth - 1).max(0),
            ',' if depth == 0 => {
                out.push(s[start..idx].trim());
                start = idx + 1;
            }
            _ => {}
        }
    }
    let tail = s[start..].trim();
    if !tail.is_empty() {
        out.push(tail);
    }
    out
}

fn split_declarations(body: &str) -> Vec<(&str, &str, bool)> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut in_q: Option<char> = None;
    let mut start = 0usize;

    for (idx, ch) in body.char_indices() {
        if let Some(q) = in_q {
            if ch == q {
                in_q = None;
            }
            continue;
        }
        match ch {
            '"' | '\'' => in_q = Some(ch),
            '(' | '[' => depth += 1,
            ')' | ']' => depth = (depth - 1).max(0),
            ';' if depth == 0 => {
                if let Some(parsed) = parse_single_decl(&body[start..idx]) {
                    out.push(parsed);
                }
                start = idx + 1;
            }
            _ => {}
        }
    }
    if let Some(parsed) = parse_single_decl(&body[start..]) {
        out.push(parsed);
    }
    out
}

fn parse_single_decl(raw: &str) -> Option<(&str, &str, bool)> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let colon = trimmed.find(':')?;
    let key = trimmed[..colon].trim();
    if key.is_empty() {
        return None;
    }
    let val_raw = trimmed[colon + 1..].trim();
    let lower_end = val_raw.to_ascii_lowercase();
    let (val, important) = if lower_end.ends_with("!important") {
        let cut = val_raw.len() - "!important".len();
        (val_raw[..cut].trim(), true)
    } else if let Some(idx) = lower_end.rfind('!') {
        if lower_end[idx + 1..].trim() == "important" {
            (val_raw[..idx].trim(), true)
        } else {
            (val_raw, false)
        }
    } else {
        (val_raw, false)
    };
    if val.is_empty() {
        None
    } else {
        Some((key, val, important))
    }
}

/// Expands CSS shorthands (`margin`, `padding`, `border`, `border-left`, `gap`, `flex`, `font`,
/// `list-style`, `overflow`, `place-items`) so downstream consumers can query normalized keys as
/// well as the original shorthand.
pub fn expand_css_declaration(key_lower: &str, val: &str, out: &mut Vec<(String, String)>) {
    out.push((key_lower.to_string(), val.to_string()));
    match key_lower {
        "margin" | "padding" => {
            let parts: Vec<&str> = val.split_whitespace().collect();
            let (t, r, b, l) = match parts.len() {
                1 => (parts[0], parts[0], parts[0], parts[0]),
                2 => (parts[0], parts[1], parts[0], parts[1]),
                3 => (parts[0], parts[1], parts[2], parts[1]),
                4 => (parts[0], parts[1], parts[2], parts[3]),
                _ => return,
            };
            out.push((format!("{}-top", key_lower), t.to_string()));
            out.push((format!("{}-right", key_lower), r.to_string()));
            out.push((format!("{}-bottom", key_lower), b.to_string()));
            out.push((format!("{}-left", key_lower), l.to_string()));
        }
        "margin-inline" => {
            let parts: Vec<&str> = val.split_whitespace().collect();
            if let Some(&first) = parts.first() {
                let second = parts.get(1).copied().unwrap_or(first);
                out.push(("margin-left".into(), first.to_string()));
                out.push(("margin-right".into(), second.to_string()));
            }
        }
        "margin-block" => {
            let parts: Vec<&str> = val.split_whitespace().collect();
            if let Some(&first) = parts.first() {
                let second = parts.get(1).copied().unwrap_or(first);
                out.push(("margin-top".into(), first.to_string()));
                out.push(("margin-bottom".into(), second.to_string()));
            }
        }
        "padding-inline" => {
            let parts: Vec<&str> = val.split_whitespace().collect();
            if let Some(&first) = parts.first() {
                let second = parts.get(1).copied().unwrap_or(first);
                out.push(("padding-left".into(), first.to_string()));
                out.push(("padding-right".into(), second.to_string()));
            }
        }
        "padding-block" => {
            let parts: Vec<&str> = val.split_whitespace().collect();
            if let Some(&first) = parts.first() {
                let second = parts.get(1).copied().unwrap_or(first);
                out.push(("padding-top".into(), first.to_string()));
                out.push(("padding-bottom".into(), second.to_string()));
            }
        }
        "border" | "border-left" | "border-top" | "border-right" | "border-bottom" => {
            if val.trim().eq_ignore_ascii_case("none") || val.trim() == "0" {
                out.push((format!("{}-width", key_lower), "0px".into()));
                return;
            }
            let (c1, _) = extract_css_colors(val);
            if let Some(c) = c1 {
                out.push((format!("{}-color", key_lower), color_to_css_string(c)));
            }
            for tok in val.split_whitespace() {
                let tl = tok.to_ascii_lowercase();
                if matches!(
                    tl.as_str(),
                    "solid" | "dashed" | "dotted" | "double" | "groove" | "ridge" | "inset" | "outset"
                ) {
                    out.push((format!("{}-style", key_lower), tl));
                } else if parse_css_px(tok, 16.0_f32, 100.0_f32).is_some() {
                    out.push((format!("{}-width", key_lower), tok.to_string()));
                }
            }
        }
        "gap" => {
            let parts: Vec<&str> = val.split_whitespace().collect();
            if let Some(&rg) = parts.first() {
                let cg = parts.get(1).copied().unwrap_or(rg);
                out.push(("row-gap".into(), rg.to_string()));
                out.push(("column-gap".into(), cg.to_string()));
            }
        }
        "flex-flow" => {
            for tok in val.split_whitespace() {
                let tl = tok.to_ascii_lowercase();
                if tl.contains("row") || tl.contains("column") {
                    out.push(("flex-direction".into(), tl));
                } else if tl.contains("wrap") {
                    out.push(("flex-wrap".into(), tl));
                }
            }
        }
        "flex" => {
            let parts: Vec<&str> = val.split_whitespace().collect();
            if parts.len() == 3 {
                out.push(("flex-grow".into(), parts[0].to_string()));
                out.push(("flex-shrink".into(), parts[1].to_string()));
                out.push(("flex-basis".into(), parts[2].to_string()));
            } else if parts.len() == 1 {
                if parts[0].ends_with('%') || parts[0].ends_with("px") || parts[0].ends_with("rem") {
                    out.push(("flex-basis".into(), parts[0].to_string()));
                } else {
                    out.push(("flex-grow".into(), parts[0].to_string()));
                }
            }
        }
        "place-items" | "place-content" => {
            let parts: Vec<&str> = val.split_whitespace().collect();
            if let Some(&first) = parts.first() {
                let second = parts.get(1).copied().unwrap_or(first);
                out.push(("align-items".into(), first.to_string()));
                out.push(("justify-content".into(), second.to_string()));
            }
        }
        "font" => {
            // Shorthand e.g. `italic bold 15px/1.5 Georgia, serif`
            let mut found_size_idx = None;
            let tokens: Vec<&str> = val.split_whitespace().collect();
            for (idx, tok) in tokens.iter().enumerate() {
                let size_part = tok.split('/').next().unwrap_or(tok);
                if (size_part.ends_with("px")
                    || size_part.ends_with("rem")
                    || size_part.ends_with("em")
                    || size_part.ends_with("pt")
                    || size_part.ends_with('%'))
                    && parse_css_px(size_part, 16.0_f32, 16.0_f32).is_some()
                {
                    out.push(("font-size".into(), size_part.to_string()));
                    if let Some((_, lh)) = tok.split_once('/') {
                        out.push(("line-height".into(), lh.to_string()));
                    }
                    found_size_idx = Some(idx);
                    break;
                }
            }
            if let Some(s_idx) = found_size_idx {
                for pre in &tokens[..s_idx] {
                    let pl = pre.to_ascii_lowercase();
                    if pl == "italic" || pl == "oblique" {
                        out.push(("font-style".into(), pl));
                    } else if pl == "bold"
                        || pl == "bolder"
                        || pl.parse::<u16>().map(|w| w >= 600).unwrap_or(false)
                    {
                        out.push(("font-weight".into(), pl));
                    }
                }
                if s_idx + 1 < tokens.len() {
                    let fam = tokens[s_idx + 1..].join(" ");
                    out.push(("font-family".into(), fam));
                }
            }
        }
        _ => {}
    }
}

#[derive(Debug, Clone, Default)]
pub struct ElementMatchInfo {
    pub tag: String,
    pub id: Option<String>,
    pub classes: Vec<String>,
    pub attrs: Vec<(String, String)>,
    pub child_index: usize,
    pub sibling_count: usize,
    pub prev_siblings: Vec<SimpleElementSig>,
}

#[derive(Debug, Clone, Default)]
pub struct SimpleElementSig {
    pub tag: String,
    pub id: Option<String>,
    pub classes: Vec<String>,
    pub attrs: Vec<(String, String)>,
}

impl ElementMatchInfo {
    pub fn to_sig(&self) -> SimpleElementSig {
        SimpleElementSig {
            tag: self.tag.clone(),
            id: self.id.clone(),
            classes: self.classes.clone(),
            attrs: self.attrs.clone(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Specificity {
    important: u8,
    inline: u8,
    ids: u16,
    classes: u16,
    tags: u16,
    order: u32,
}

#[derive(Debug, Clone)]
enum Combinator {
    Descendant,
    Child,
    AdjacentSibling,
    GeneralSibling,
}

#[derive(Debug, Clone)]
enum AttrOp {
    Exists,
    Equals,
    WordIncludes,
    DashPrefix,
    StartsWith,
    EndsWith,
    Contains,
}

#[derive(Debug, Clone)]
struct AttrMatcher {
    name: String,
    op: AttrOp,
    val: String,
    case_insensitive: bool,
}

#[derive(Debug, Clone)]
enum PseudoMatcher {
    Root,
    FirstChild,
    LastChild,
    OnlyChild,
    NthChildEven,
    NthChildOdd,
    NthChildFormula(i32, i32),
    Not(Vec<CompoundSelector>),
    Is(Vec<SelectorChain>),
    Where(Vec<SelectorChain>),
}

#[derive(Debug, Clone, Default)]
struct CompoundSelector {
    tag: Option<String>,
    id: Option<String>,
    classes: Vec<String>,
    attrs: Vec<AttrMatcher>,
    pseudos: Vec<PseudoMatcher>,
    is_hover: bool,
}

#[derive(Debug, Clone)]
struct SelectorChain {
    /// Stored left-to-right: `first` followed by `(combinator, next_compound)`
    first: CompoundSelector,
    rest: Vec<(Combinator, CompoundSelector)>,
    spec_ids: u16,
    spec_classes: u16,
    spec_tags: u16,
}

impl SelectorChain {
    fn has_hover(&self) -> bool {
        self.first.is_hover || self.rest.iter().any(|(_, c)| c.is_hover)
    }

    fn rightmost(&self) -> &CompoundSelector {
        self.rest.last().map(|(_, c)| c).unwrap_or(&self.first)
    }
}

#[derive(Debug, Clone)]
struct ParsedRule {
    chain: SelectorChain,
    declarations: Vec<(String, String, bool)>,
    order: u32,
}

#[derive(Debug, Clone, Default)]
struct RuleIndex {
    by_id: HashMap<String, Vec<usize>>,
    by_class: HashMap<String, Vec<usize>>,
    by_tag: HashMap<String, Vec<usize>>,
    universal: Vec<usize>,
}

impl RuleIndex {
    fn insert(&mut self, rule_idx: usize, rightmost: &CompoundSelector) {
        if let Some(id) = &rightmost.id {
            self.by_id
                .entry(id.to_ascii_lowercase())
                .or_default()
                .push(rule_idx);
        } else if let Some(first_cls) = rightmost.classes.first() {
            self.by_class
                .entry(first_cls.clone())
                .or_default()
                .push(rule_idx);
        } else if let Some(tag) = &rightmost.tag {
            self.by_tag
                .entry(tag.clone())
                .or_default()
                .push(rule_idx);
        } else {
            self.universal.push(rule_idx);
        }
    }

    fn collect_candidates(&self, elem: &ElementMatchInfo, out: &mut Vec<usize>) {
        out.clear();
        out.extend_from_slice(&self.universal);
        if let Some(tag_rules) = self.by_tag.get(&elem.tag) {
            out.extend_from_slice(tag_rules);
        }
        for cls in &elem.classes {
            if let Some(cls_rules) = self.by_class.get(cls) {
                out.extend_from_slice(cls_rules);
            }
        }
        if let Some(id) = &elem.id {
            let id_low = id.to_ascii_lowercase();
            if let Some(id_rules) = self.by_id.get(&id_low) {
                out.extend_from_slice(id_rules);
            }
        }
        if out.len() > 1 {
            out.sort_unstable();
            out.dedup();
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct CssStylesheet {
    pub root_vars: HashMap<String, String>,
    pub import_urls: Vec<String>,
    rules: Vec<ParsedRule>,
    normal_index: RuleIndex,
    hover_index: RuleIndex,
    next_order: u32,
}

const MAX_CSS_INPUT_BYTES: usize = 512 * 1024;
const MAX_CSS_RULES: usize = 6_000;
const MAX_CSS_NESTING_DEPTH: usize = 16;

impl CssStylesheet {
    pub fn add_css(&mut self, raw_css: &str) {
        if self.rules.len() >= MAX_CSS_RULES {
            return;
        }
        let clipped = if raw_css.len() > MAX_CSS_INPUT_BYTES {
            let mut end = MAX_CSS_INPUT_BYTES;
            while end > 0 && !raw_css.is_char_boundary(end) {
                end -= 1;
            }
            &raw_css[..end]
        } else {
            raw_css
        };
        let stripped = strip_css_comments(clipped);
        self.parse_stylesheet_block(&stripped, 0);
    }

    fn parse_stylesheet_block(&mut self, css: &str, depth_level: usize) {
        if depth_level >= MAX_CSS_NESTING_DEPTH || self.rules.len() >= MAX_CSS_RULES {
            return;
        }
        let bytes = css.as_bytes();
        let mut pos = 0usize;

        while pos < bytes.len() {
            if self.rules.len() >= MAX_CSS_RULES {
                break;
            }
            while pos < bytes.len() && bytes[pos].is_ascii_whitespace() {
                pos += 1;
            }
            if pos >= bytes.len() {
                break;
            }

            // Handle semicolon-terminated `@import`, `@charset`, `@namespace`, `@layer foo;`
            if bytes[pos] == b'@' {
                let next_semi = css[pos..].find(';');
                let next_brace = css[pos..].find('{');
                if let Some(semi_off) = next_semi {
                    if next_brace.map(|b| semi_off < b).unwrap_or(true) {
                        let stmt = css[pos..pos + semi_off].trim();
                        if stmt.len() >= 7 && stmt[..7].eq_ignore_ascii_case("@import") {
                            if let Some(u) = extract_import_target(&stmt[7..]) {
                                self.import_urls.push(u);
                            }
                        }
                        pos += semi_off + 1;
                        continue;
                    }
                }
            }

            let open_brace = match css[pos..].find('{') {
                Some(idx) => pos + idx,
                None => break,
            };
            let prelude = css[pos..open_brace].trim();
            pos = open_brace + 1;

            let body_start = pos;
            let mut depth = 1i32;
            let mut in_q: Option<u8> = None;
            while pos < bytes.len() && depth > 0 {
                let b = bytes[pos];
                if let Some(q) = in_q {
                    if b == b'\\' && pos + 1 < bytes.len() {
                        pos += 2;
                        continue;
                    }
                    if b == q {
                        in_q = None;
                    }
                    pos += 1;
                    continue;
                }
                match b {
                    b'"' | b'\'' => in_q = Some(b),
                    b'{' => depth += 1,
                    b'}' => depth -= 1,
                    _ => {}
                }
                pos += 1;
            }
            let body_end = pos.saturating_sub(1);
            let body = if body_end >= body_start && body_end <= css.len() {
                &css[body_start..body_end]
            } else {
                ""
            };

            let prelude_lower = prelude.to_ascii_lowercase();
            if prelude_lower.starts_with("@keyframes")
                || prelude_lower.starts_with("@-webkit-keyframes")
                || prelude_lower.starts_with("@font-face")
                || prelude_lower.starts_with("@counter-style")
                || prelude_lower.starts_with("@page")
            {
                continue;
            }
            if prelude_lower.starts_with("@media") {
                if media_query_matches_desktop(&prelude_lower[6..]) {
                    self.parse_stylesheet_block(body, depth_level + 1);
                }
                continue;
            }
            if prelude_lower.starts_with("@supports")
                || prelude_lower.starts_with("@layer")
                || prelude_lower.starts_with("@container")
            {
                self.parse_stylesheet_block(body, depth_level + 1);
                continue;
            }
            if prelude_lower.starts_with('@') {
                continue;
            }

            let raw_decls = split_declarations(body);
            if raw_decls.is_empty() {
                continue;
            }

            let mut expanded_decls: Vec<(String, String, bool)> = Vec::new();
            for (k, v, imp) in raw_decls {
                if k.starts_with("--") {
                    expanded_decls.push((k.to_ascii_lowercase(), v.to_string(), imp));
                } else {
                    let kl = k.to_ascii_lowercase();
                    let mut tmp = Vec::new();
                    expand_css_declaration(&kl, v, &mut tmp);
                    for (ek, ev) in tmp {
                        expanded_decls.push((ek, ev, imp));
                    }
                }
            }

            for sel_str in split_top_level_commas(prelude) {
                let s_trim = sel_str.trim();
                if s_trim.is_empty() {
                    continue;
                }
                let s_low = s_trim.to_ascii_lowercase();
                if s_low == ":root" || s_low == "html" || s_low == "body" || s_low == "*" {
                    for (k, v, _) in &expanded_decls {
                        if k.starts_with("--") {
                            self.root_vars.insert(k.clone(), v.clone());
                        }
                    }
                }
                if let Some(chain) = parse_selector_chain(s_trim) {
                    let order = self.next_order;
                    self.next_order += 1;
                    let rule_idx = self.rules.len();
                    let is_hov = chain.has_hover();
                    let rightmost = chain.rightmost().clone();
                    self.rules.push(ParsedRule {
                        chain,
                        declarations: expanded_decls.clone(),
                        order,
                    });
                    if is_hov {
                        self.hover_index.insert(rule_idx, &rightmost);
                    } else {
                        self.normal_index.insert(rule_idx, &rightmost);
                    }
                }
            }
        }
    }

    pub fn resolve_vars(
        &self,
        raw_val: &str,
        scoped_vars: Option<&HashMap<String, String>>,
    ) -> String {
        let mut current = raw_val.trim().to_string();
        for _ in 0..8 {
            let lower = current.to_ascii_lowercase();
            let Some(v_idx) = lower.find("var(") else {
                break;
            };
            let Some(rel_end) = find_matching_paren(&current[v_idx..]) else {
                break;
            };
            let inner = &current[v_idx + 4..v_idx + rel_end];
            let (var_name, fallback) = match split_first_top_level_comma(inner) {
                Some((vn, fb)) => (vn.trim(), Some(fb.trim())),
                None => (inner.trim(), None),
            };
            let lookup_key = var_name.to_ascii_lowercase();
            let resolved = scoped_vars
                .and_then(|sv| sv.get(&lookup_key))
                .or_else(|| self.root_vars.get(&lookup_key))
                .cloned()
                .or_else(|| fallback.map(|f| f.to_string()))
                .unwrap_or_default();
            current = format!(
                "{}{}{}",
                &current[..v_idx],
                resolved,
                &current[v_idx + rel_end + 1..]
            );
        }
        current
    }

    /// Computes cascaded CSS declarations for `elem` given its ancestor chain (outermost -> parent),
    /// merging inline `style="..."` with true W3C specificity and `!important` precedence.
    pub fn compute_style(
        &self,
        elem: &ElementMatchInfo,
        ancestors: &[ElementMatchInfo],
        inline_style: Option<&str>,
    ) -> HashMap<String, String> {
        let mut best: HashMap<String, (Specificity, String)> = HashMap::new();
        let mut local_vars: HashMap<String, String> = HashMap::new();
        let mut candidates = Vec::new();
        self.normal_index.collect_candidates(elem, &mut candidates);

        for &rule_idx in &candidates {
            let rule = &self.rules[rule_idx];
            if chain_matches(&rule.chain, elem, ancestors) {
                for (k, v, imp) in &rule.declarations {
                    let spec = Specificity {
                        important: u8::from(*imp),
                        inline: 0,
                        ids: rule.chain.spec_ids,
                        classes: rule.chain.spec_classes,
                        tags: rule.chain.spec_tags,
                        order: rule.order,
                    };
                    if k.starts_with("--") {
                        local_vars.insert(k.clone(), v.clone());
                    }
                    let replace = match best.get(k) {
                        Some((prev_spec, _)) => spec >= *prev_spec,
                        None => true,
                    };
                    if replace {
                        best.insert(k.clone(), (spec, v.clone()));
                    }
                }
            }
        }

        if let Some(style_str) = inline_style {
            let mut order_off = self.next_order + 10_000;
            for (k, v, imp) in split_declarations(style_str) {
                if k.starts_with("--") {
                    local_vars.insert(k.to_ascii_lowercase(), v.to_string());
                } else {
                    let kl = k.to_ascii_lowercase();
                    let mut expanded = Vec::new();
                    expand_css_declaration(&kl, v, &mut expanded);
                    for (ek, ev) in expanded {
                        order_off += 1;
                        let spec = Specificity {
                            important: u8::from(imp),
                            inline: 1,
                            ids: 0,
                            classes: 0,
                            tags: 0,
                            order: order_off,
                        };
                        let replace = match best.get(&ek) {
                            Some((prev_spec, _)) => spec >= *prev_spec,
                            None => true,
                        };
                        if replace {
                            best.insert(ek, (spec, ev));
                        }
                    }
                }
            }
        }

        let mut resolved_map = HashMap::with_capacity(best.len());
        for (k, (_, raw_v)) in best {
            if !k.starts_with("--") {
                let final_v = self.resolve_vars(&raw_v, Some(&local_vars));
                if !final_v.trim().is_empty() {
                    resolved_map.insert(k, final_v);
                }
            }
        }

        // Apply built-in W3.CSS / Bootstrap / Tailwind utility fallbacks ONLY for properties not already set!
        apply_framework_utility_fallbacks(elem, &mut resolved_map);
        resolved_map
    }

    /// Computes `:hover` CSS declarations (`hover_background`, `hover_color`, `border-color`, etc.)
    /// for interactive rollover rendering in SpaceBrowser!
    pub fn compute_hover_style(
        &self,
        elem: &ElementMatchInfo,
        ancestors: &[ElementMatchInfo],
    ) -> HashMap<String, String> {
        let mut best: HashMap<String, (Specificity, String)> = HashMap::new();
        let mut candidates = Vec::new();
        self.hover_index.collect_candidates(elem, &mut candidates);
        for &rule_idx in &candidates {
            let rule = &self.rules[rule_idx];
            if chain_matches(&rule.chain, elem, ancestors) {
                for (k, v, imp) in &rule.declarations {
                    if k.starts_with("--") {
                        continue;
                    }
                    let spec = Specificity {
                        important: u8::from(*imp),
                        inline: 0,
                        ids: rule.chain.spec_ids,
                        classes: rule.chain.spec_classes,
                        tags: rule.chain.spec_tags,
                        order: rule.order,
                    };
                    let replace = match best.get(k) {
                        Some((prev_spec, _)) => spec >= *prev_spec,
                        None => true,
                    };
                    if replace {
                        best.insert(k.clone(), (spec, v.clone()));
                    }
                }
            }
        }
        let mut out = HashMap::with_capacity(best.len());
        for (k, (_, raw_v)) in best {
            let final_v = self.resolve_vars(&raw_v, None);
            if !final_v.trim().is_empty() {
                out.insert(k, final_v);
            }
        }
        apply_framework_hover_fallbacks(elem, &mut out);
        out
    }
}

fn split_first_top_level_comma(s: &str) -> Option<(&str, &str)> {
    let mut depth = 0i32;
    let mut in_q: Option<char> = None;
    for (idx, ch) in s.char_indices() {
        if let Some(q) = in_q {
            if ch == q {
                in_q = None;
            }
            continue;
        }
        match ch {
            '"' | '\'' => in_q = Some(ch),
            '(' | '[' => depth += 1,
            ')' | ']' => depth = (depth - 1).max(0),
            ',' if depth == 0 => return Some((&s[..idx], &s[idx + 1..])),
            _ => {}
        }
    }
    None
}

fn extract_import_target(rest: &str) -> Option<String> {
    let r = rest.trim();
    if r.len() >= 4 && r[..4].eq_ignore_ascii_case("url(") {
        let end = r.find(')')?;
        let trailing = r[end + 1..].trim();
        if !trailing.is_empty() && !media_query_matches_desktop(&trailing.to_ascii_lowercase()) {
            return None;
        }
        let u = r[4..end].trim().trim_matches('"').trim_matches('\'');
        return if u.is_empty() { None } else { Some(u.to_string()) };
    }
    if let Some(q) = r.chars().next() {
        if q == '"' || q == '\'' {
            let after = &r[1..];
            let end = after.find(q)?;
            let trailing = after[end + 1..].trim();
            if !trailing.is_empty() && !media_query_matches_desktop(&trailing.to_ascii_lowercase()) {
                return None;
            }
            let u = after[..end].trim();
            return if u.is_empty() { None } else { Some(u.to_string()) };
        }
    }
    None
}

fn media_query_matches_desktop(q_lower: &str) -> bool {
    let q = q_lower.trim();
    if q.contains("print") && !q.contains("screen") && !q.contains("all") {
        return false;
    }
    let q_compact: String = q.chars().filter(|c| !c.is_whitespace()).collect();
    if q.contains("speech")
        || q_compact.contains("prefers-color-scheme:dark")
        || q_compact.contains("prefers-contrast:more")
        || q_compact.contains("(inverted-colors")
    {
        return false;
    }
    // Check `min-width` / `max-width` constraints against our 1280px desktop viewport
    let mut scan = q;
    while let Some(idx) = scan.find("max-width") {
        let after = &scan[idx + 9..];
        if let Some(colon) = after.find(':') {
            let rest = after[colon + 1..].trim_start();
            let val_tok: String = rest
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '.')
                .collect();
            if let Some(px) = parse_css_px(&val_tok, 16.0_f32, VIEWPORT_WIDTH_PX) {
                if VIEWPORT_WIDTH_PX > px {
                    return false;
                }
            }
        }
        scan = &after[1.min(after.len())..];
    }
    let mut scan2 = q;
    while let Some(idx) = scan2.find("min-width") {
        let after = &scan2[idx + 9..];
        if let Some(colon) = after.find(':') {
            let rest = after[colon + 1..].trim_start();
            let val_tok: String = rest
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '.')
                .collect();
            if let Some(px) = parse_css_px(&val_tok, 16.0_f32, VIEWPORT_WIDTH_PX) {
                if VIEWPORT_WIDTH_PX < px {
                    return false;
                }
            }
        }
        scan2 = &after[1.min(after.len())..];
    }
    true
}

pub fn strip_css_comments(css: &str) -> String {
    let bytes = css.as_bytes();
    let mut out = String::with_capacity(css.len());
    let mut i = 0usize;
    let mut in_q: Option<u8> = None;
    let mut chunk_start = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = in_q {
            if b == b'\\' && i + 1 < bytes.len() {
                i += 2;
                continue;
            }
            if b == q {
                in_q = None;
            }
            i += 1;
            continue;
        }
        if b == b'"' || b == b'\'' {
            in_q = Some(b);
            i += 1;
            continue;
        }
        if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'*' {
            out.push_str(&css[chunk_start..i]);
            i += 2;
            while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            if i + 1 < bytes.len() {
                i += 2;
            } else {
                i = bytes.len();
            }
            chunk_start = i;
            continue;
        }
        i += 1;
    }
    if chunk_start < css.len() {
        out.push_str(&css[chunk_start..]);
    }
    out
}

fn parse_selector_chain(raw: &str) -> Option<SelectorChain> {
    let s = raw.trim();
    if s.is_empty() {
        return None;
    }

    // Reject transient interactive states & generated pseudo-elements (`:hover` is parsed with `is_hover: true`
    // so `compute_style` skips it while `compute_hover_style` cascades rollover colors!)
    let s_low = s.to_ascii_lowercase();
    // Reject legacy IE6/IE7 Star-HTML hacks (`* html ...`, `*+html ...`) that modern browsers ignore
    if s_low.starts_with("* html")
        || s_low.starts_with("*+html")
        || s_low.starts_with("* + html")
    {
        return None;
    }
    for ignore in [
        ":focus",
        ":focus-visible",
        ":focus-within",
        ":visited",
        ":active",
        ":disabled",
        ":checked",
        ":target",
        ":invalid",
        ":placeholder-shown",
        "::before",
        "::after",
        ":before",
        ":after",
        "::placeholder",
        "::selection",
        "::marker",
        "::first-letter",
        "::first-line",
    ] {
        if s_low.contains(ignore) {
            return None;
        }
    }

    // Tokenize top-level combinators (` `, `>`, `+`, `~`) while respecting `(...)` and `[...]`
    let mut parts: Vec<(Option<Combinator>, String)> = Vec::new();
    let mut cur = String::new();
    let mut pending_comb: Option<Combinator> = None;
    let mut depth = 0i32;
    let mut in_q: Option<char> = None;

    for ch in s.chars() {
        if let Some(q) = in_q {
            cur.push(ch);
            if ch == q {
                in_q = None;
            }
            continue;
        }
        match ch {
            '"' | '\'' => {
                in_q = Some(ch);
                cur.push(ch);
            }
            '(' | '[' => {
                depth += 1;
                cur.push(ch);
            }
            ')' | ']' => {
                depth = (depth - 1).max(0);
                cur.push(ch);
            }
            '>' | '+' | '~' if depth == 0 => {
                if !cur.trim().is_empty() {
                    parts.push((pending_comb.take(), cur.trim().to_string()));
                    cur.clear();
                }
                pending_comb = Some(match ch {
                    '>' => Combinator::Child,
                    '+' => Combinator::AdjacentSibling,
                    _ => Combinator::GeneralSibling,
                });
            }
            c if c.is_whitespace() && depth == 0 => {
                if !cur.trim().is_empty() {
                    parts.push((pending_comb.take(), cur.trim().to_string()));
                    cur.clear();
                    pending_comb = Some(Combinator::Descendant);
                }
            }
            _ => cur.push(ch),
        }
    }
    if !cur.trim().is_empty() {
        parts.push((pending_comb.take(), cur.trim().to_string()));
    }
    if parts.is_empty() {
        return None;
    }

    let mut spec_ids = 0u16;
    let mut spec_classes = 0u16;
    let mut spec_tags = 0u16;

    let first_comp = parse_compound_selector(&parts[0].1, &mut spec_ids, &mut spec_classes, &mut spec_tags)?;
    let mut rest = Vec::with_capacity(parts.len().saturating_sub(1));
    for (comb_opt, comp_str) in parts.into_iter().skip(1) {
        let comb = comb_opt.unwrap_or(Combinator::Descendant);
        let comp = parse_compound_selector(&comp_str, &mut spec_ids, &mut spec_classes, &mut spec_tags)?;
        rest.push((comb, comp));
    }

    Some(SelectorChain {
        first: first_comp,
        rest,
        spec_ids,
        spec_classes,
        spec_tags,
    })
}

fn parse_compound_selector(
    raw: &str,
    spec_ids: &mut u16,
    spec_classes: &mut u16,
    spec_tags: &mut u16,
) -> Option<CompoundSelector> {
    let mut comp = CompoundSelector::default();
    let bytes = raw.as_bytes();
    let mut i = 0usize;

    while i < bytes.len() {
        let ch = raw[i..].chars().next()?;
        if ch == '*' {
            i += 1;
            continue;
        }
        if ch == '#' {
            i += 1;
            let start = i;
            while i < bytes.len() {
                let c = raw[i..].chars().next().unwrap();
                if c.is_alphanumeric() || c == '-' || c == '_' || c == '\\' {
                    i += c.len_utf8();
                } else {
                    break;
                }
            }
            if i == start {
                return None;
            }
            comp.id = Some(raw[start..i].replace('\\', ""));
            *spec_ids += 1;
            continue;
        }
        if ch == '.' {
            i += 1;
            let start = i;
            while i < bytes.len() {
                let c = raw[i..].chars().next().unwrap();
                if c.is_alphanumeric() || c == '-' || c == '_' || c == '\\' || c == ':' || c == '/' {
                    if c == ':' && !raw[..i].ends_with('\\') {
                        break;
                    }
                    i += c.len_utf8();
                } else {
                    break;
                }
            }
            if i == start {
                return None;
            }
            comp.classes
                .push(raw[start..i].replace('\\', "").to_ascii_lowercase());
            *spec_classes += 1;
            continue;
        }
        if ch == '[' {
            let end_rel = raw[i..].find(']')?;
            let inside = raw[i + 1..i + end_rel].trim();
            i += end_rel + 1;
            if let Some(am) = parse_attr_matcher(inside) {
                comp.attrs.push(am);
                *spec_classes += 1;
            }
            continue;
        }
        if ch == ':' {
            i += 1;
            if i < bytes.len() && bytes[i] == b':' {
                return None;
            }
            let name_start = i;
            while i < bytes.len() {
                let c = raw[i..].chars().next().unwrap();
                if c.is_ascii_alphanumeric() || c == '-' {
                    i += 1;
                } else {
                    break;
                }
            }
            let p_name = raw[name_start..i].to_ascii_lowercase();
            let arg = if i < bytes.len() && bytes[i] == b'(' {
                let end_p = find_matching_paren(&raw[i..])?;
                let inner = &raw[i + 1..i + end_p];
                i += end_p + 1;
                Some(inner.trim())
            } else {
                None
            };

            match p_name.as_str() {
                "link" | "any-link" => {
                    *spec_classes += 1;
                }
                "hover" => {
                    comp.is_hover = true;
                    *spec_classes += 1;
                }
                "root" => {
                    comp.pseudos.push(PseudoMatcher::Root);
                    *spec_classes += 1;
                }
                "first-child" | "first-of-type" => {
                    comp.pseudos.push(PseudoMatcher::FirstChild);
                    *spec_classes += 1;
                }
                "last-child" | "last-of-type" => {
                    comp.pseudos.push(PseudoMatcher::LastChild);
                    *spec_classes += 1;
                }
                "only-child" | "only-of-type" => {
                    comp.pseudos.push(PseudoMatcher::OnlyChild);
                    *spec_classes += 1;
                }
                "nth-child" | "nth-of-type" => {
                    if let Some(a) = arg {
                        let al = a.to_ascii_lowercase().replace(' ', "");
                        if al == "even" || al == "2n" {
                            comp.pseudos.push(PseudoMatcher::NthChildEven);
                        } else if al == "odd" || al == "2n+1" {
                            comp.pseudos.push(PseudoMatcher::NthChildOdd);
                        } else if let Some((mul, off)) = parse_nth_formula(&al) {
                            comp.pseudos.push(PseudoMatcher::NthChildFormula(mul, off));
                        }
                        *spec_classes += 1;
                    }
                }
                "not" => {
                    if let Some(a) = arg {
                        let mut neg_list = Vec::new();
                        for sub in split_top_level_commas(a) {
                            if let Some(nc) =
                                parse_compound_selector(sub, spec_ids, spec_classes, spec_tags)
                            {
                                neg_list.push(nc);
                            }
                        }
                        if !neg_list.is_empty() {
                            comp.pseudos.push(PseudoMatcher::Not(neg_list));
                        }
                    }
                }
                "is" | "matches" => {
                    if let Some(a) = arg {
                        let mut chains = Vec::new();
                        let mut max_sp = (0u16, 0u16, 0u16);
                        for sub in split_top_level_commas(a) {
                            if let Some(ch) = parse_selector_chain(sub) {
                                max_sp = max_sp.max((ch.spec_ids, ch.spec_classes, ch.spec_tags));
                                chains.push(ch);
                            }
                        }
                        *spec_ids += max_sp.0;
                        *spec_classes += max_sp.1;
                        *spec_tags += max_sp.2;
                        if !chains.is_empty() {
                            comp.pseudos.push(PseudoMatcher::Is(chains));
                        }
                    }
                }
                "where" => {
                    if let Some(a) = arg {
                        let chains: Vec<SelectorChain> = split_top_level_commas(a)
                            .into_iter()
                            .filter_map(parse_selector_chain)
                            .collect();
                        if !chains.is_empty() {
                            comp.pseudos.push(PseudoMatcher::Where(chains));
                        }
                    }
                }
                _ => return None,
            }
            continue;
        }

        // Element / tag name at start of compound selector
        let start = i;
        while i < bytes.len() {
            let c = raw[i..].chars().next().unwrap();
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                i += 1;
            } else {
                break;
            }
        }
        if i == start {
            return None;
        }
        comp.tag = Some(raw[start..i].to_ascii_lowercase());
        *spec_tags += 1;
    }

    Some(comp)
}

fn parse_nth_formula(s: &str) -> Option<(i32, i32)> {
    if let Ok(exact) = s.parse::<i32>() {
        return Some((0, exact));
    }
    let n_pos = s.find('n')?;
    let a_part = &s[..n_pos];
    let a = match a_part {
        "" | "+" => 1,
        "-" => -1,
        other => other.parse::<i32>().ok()?,
    };
    let b_part = &s[n_pos + 1..];
    let b = if b_part.is_empty() {
        0
    } else {
        b_part.parse::<i32>().ok()?
    };
    Some((a, b))
}

fn parse_attr_matcher(inside: &str) -> Option<AttrMatcher> {
    let ops = [
        ("~=", AttrOp::WordIncludes),
        ("|=", AttrOp::DashPrefix),
        ("^=", AttrOp::StartsWith),
        ("$=", AttrOp::EndsWith),
        ("*=", AttrOp::Contains),
        ("=", AttrOp::Equals),
    ];
    for (sym, op) in ops {
        if let Some((lhs, rhs)) = inside.split_once(sym) {
            let name = lhs.trim().to_ascii_lowercase();
            let mut r = rhs.trim();
            let mut ci = false;
            if r.ends_with(" i") || r.ends_with(" I") {
                ci = true;
                r = r[..r.len() - 2].trim();
            }
            let val = r.trim_matches('"').trim_matches('\'').to_string();
            return Some(AttrMatcher {
                name,
                op,
                val,
                case_insensitive: ci,
            });
        }
    }
    let name = inside.trim().to_ascii_lowercase();
    if name.is_empty() {
        None
    } else {
        Some(AttrMatcher {
            name,
            op: AttrOp::Exists,
            val: String::new(),
            case_insensitive: false,
        })
    }
}

fn attr_matches(am: &AttrMatcher, attrs: &[(String, String)]) -> bool {
    let Some((_, actual_raw)) = attrs.iter().find(|(k, _)| k == &am.name) else {
        return false;
    };
    if matches!(am.op, AttrOp::Exists) {
        return true;
    }
    let (actual, expected) = if am.case_insensitive || am.name == "type" || am.name == "rel" {
        (actual_raw.to_ascii_lowercase(), am.val.to_ascii_lowercase())
    } else {
        (actual_raw.clone(), am.val.clone())
    };
    match am.op {
        AttrOp::Exists => true,
        AttrOp::Equals => actual == expected,
        AttrOp::WordIncludes => actual.split_whitespace().any(|w| w == expected),
        AttrOp::DashPrefix => actual == expected || actual.starts_with(&format!("{}-", expected)),
        AttrOp::StartsWith => !expected.is_empty() && actual.starts_with(&expected),
        AttrOp::EndsWith => !expected.is_empty() && actual.ends_with(&expected),
        AttrOp::Contains => !expected.is_empty() && actual.contains(&expected),
    }
}

fn compound_matches_sig(comp: &CompoundSelector, sig: &SimpleElementSig) -> bool {
    if let Some(t) = &comp.tag {
        if &sig.tag != t {
            return false;
        }
    }
    if let Some(req_id) = &comp.id {
        let Some(actual_id) = &sig.id else {
            return false;
        };
        if !actual_id.eq_ignore_ascii_case(req_id) {
            return false;
        }
    }
    for req_cls in &comp.classes {
        if !sig.classes.iter().any(|c| c == req_cls) {
            return false;
        }
    }
    for am in &comp.attrs {
        if !attr_matches(am, &sig.attrs) {
            return false;
        }
    }
    true
}

fn compound_matches_elem(
    comp: &CompoundSelector,
    elem: &ElementMatchInfo,
    ancestors: &[ElementMatchInfo],
) -> bool {
    if let Some(t) = &comp.tag {
        if &elem.tag != t {
            return false;
        }
    }
    if let Some(req_id) = &comp.id {
        let Some(actual_id) = &elem.id else {
            return false;
        };
        if !actual_id.eq_ignore_ascii_case(req_id) {
            return false;
        }
    }
    for req_cls in &comp.classes {
        if !elem.classes.iter().any(|c| c == req_cls) {
            return false;
        }
    }
    for am in &comp.attrs {
        if !attr_matches(am, &elem.attrs) {
            return false;
        }
    }

    let nth_1 = (elem.child_index + 1) as i32;
    for pm in &comp.pseudos {
        match pm {
            PseudoMatcher::Root => {
                if elem.tag != "html" && !ancestors.is_empty() {
                    return false;
                }
            }
            PseudoMatcher::FirstChild => {
                if elem.child_index != 0 {
                    return false;
                }
            }
            PseudoMatcher::LastChild => {
                if elem.sibling_count > 0 && elem.child_index + 1 != elem.sibling_count {
                    return false;
                }
            }
            PseudoMatcher::OnlyChild => {
                if elem.sibling_count > 1 {
                    return false;
                }
            }
            PseudoMatcher::NthChildEven => {
                if nth_1 % 2 != 0 {
                    return false;
                }
            }
            PseudoMatcher::NthChildOdd => {
                if nth_1 % 2 == 0 {
                    return false;
                }
            }
            PseudoMatcher::NthChildFormula(a, b) => {
                if *a == 0 {
                    if nth_1 != *b {
                        return false;
                    }
                } else {
                    let diff = nth_1 - *b;
                    if diff % *a != 0 || diff / *a < 0 {
                        return false;
                    }
                }
            }
            PseudoMatcher::Not(neg_list) => {
                if neg_list
                    .iter()
                    .any(|nc| compound_matches_elem(nc, elem, ancestors))
                {
                    return false;
                }
            }
            PseudoMatcher::Is(chains) | PseudoMatcher::Where(chains) => {
                if !chains.iter().any(|ch| chain_matches(ch, elem, ancestors)) {
                    return false;
                }
            }
        }
    }
    true
}

fn chain_matches(
    chain: &SelectorChain,
    elem: &ElementMatchInfo,
    ancestors: &[ElementMatchInfo],
) -> bool {
    if chain.rest.is_empty() {
        return compound_matches_elem(&chain.first, elem, ancestors);
    }

    // Match right-to-left: build flat sequence `(comp_0, comb_1, comp_1, ..., comb_k, comp_k)`
    let mut comps: Vec<&CompoundSelector> = Vec::with_capacity(chain.rest.len() + 1);
    let mut combs: Vec<&Combinator> = Vec::with_capacity(chain.rest.len());
    comps.push(&chain.first);
    for (cb, cp) in &chain.rest {
        combs.push(cb);
        comps.push(cp);
    }

    let last_idx = comps.len() - 1;
    if !compound_matches_elem(comps[last_idx], elem, ancestors) {
        return false;
    }

    match_chain_step(last_idx, &comps, &combs, elem, ancestors)
}

fn match_chain_step(
    comp_idx: usize,
    comps: &[&CompoundSelector],
    combs: &[&Combinator],
    curr_elem: &ElementMatchInfo,
    curr_ancestors: &[ElementMatchInfo],
) -> bool {
    if comp_idx == 0 {
        return true;
    }
    let comb = combs[comp_idx - 1];
    let target_comp = comps[comp_idx - 1];

    match comb {
        Combinator::Child => {
            let Some((parent, grand_ancs)) = curr_ancestors.split_last() else {
                return false;
            };
            compound_matches_elem(target_comp, parent, grand_ancs)
                && match_chain_step(comp_idx - 1, comps, combs, parent, grand_ancs)
        }
        Combinator::Descendant => {
            for idx in (0..curr_ancestors.len()).rev() {
                let anc = &curr_ancestors[idx];
                let anc_ancs = &curr_ancestors[..idx];
                if compound_matches_elem(target_comp, anc, anc_ancs)
                    && match_chain_step(comp_idx - 1, comps, combs, anc, anc_ancs)
                {
                    return true;
                }
            }
            false
        }
        Combinator::AdjacentSibling => {
            let Some(prev_sig) = curr_elem.prev_siblings.last() else {
                return false;
            };
            if !compound_matches_sig(target_comp, prev_sig) {
                return false;
            }
            if comp_idx - 1 == 0 {
                return true;
            }
            let synth = ElementMatchInfo {
                tag: prev_sig.tag.clone(),
                id: prev_sig.id.clone(),
                classes: prev_sig.classes.clone(),
                attrs: prev_sig.attrs.clone(),
                child_index: curr_elem.prev_siblings.len().saturating_sub(1),
                sibling_count: curr_elem.sibling_count,
                prev_siblings: curr_elem.prev_siblings[..curr_elem.prev_siblings.len() - 1].to_vec(),
            };
            match_chain_step(comp_idx - 1, comps, combs, &synth, curr_ancestors)
        }
        Combinator::GeneralSibling => {
            for s_idx in (0..curr_elem.prev_siblings.len()).rev() {
                let sig = &curr_elem.prev_siblings[s_idx];
                if compound_matches_sig(target_comp, sig) {
                    if comp_idx - 1 == 0 {
                        return true;
                    }
                    let synth = ElementMatchInfo {
                        tag: sig.tag.clone(),
                        id: sig.id.clone(),
                        classes: sig.classes.clone(),
                        attrs: sig.attrs.clone(),
                        child_index: s_idx,
                        sibling_count: curr_elem.sibling_count,
                        prev_siblings: curr_elem.prev_siblings[..s_idx].to_vec(),
                    };
                    if match_chain_step(comp_idx - 1, comps, combs, &synth, curr_ancestors) {
                        return true;
                    }
                }
            }
            false
        }
    }
}

/// Built-in W3.CSS (`w3schools.com`), Bootstrap, and Tailwind CSS utility fallbacks so dynamic
/// database apps and tutorial pages render faithfully even when CDN CSS uses complex JS loaders.
fn apply_framework_utility_fallbacks(
    elem: &ElementMatchInfo,
    map: &mut HashMap<String, String>,
) {
    for cls in &elem.classes {
        let c = cls.as_str();
        match c {
            // Visibility
            "hidden" | "d-none" | "w3-hide" | "w3-hide-large" | "sr-only" | "visually-hidden" => {
                map.entry("display".into()).or_insert_with(|| "none".into());
            }
            // Flex & Grid containers
            "flex" | "d-flex" | "w3-bar" => {
                map.entry("display".into()).or_insert_with(|| "flex".into());
            }
            "inline-flex" | "d-inline-flex" => {
                map.entry("display".into())
                    .or_insert_with(|| "inline-flex".into());
            }
            "flex-col" | "flex-column" => {
                map.entry("flex-direction".into())
                    .or_insert_with(|| "column".into());
            }
            "grid" | "d-grid" => {
                map.entry("display".into()).or_insert_with(|| "grid".into());
            }
            "grid-cols-2" => {
                map.entry("display".into()).or_insert_with(|| "grid".into());
                map.entry("grid-template-columns".into())
                    .or_insert_with(|| "repeat(2, 1fr)".into());
            }
            "grid-cols-3" => {
                map.entry("display".into()).or_insert_with(|| "grid".into());
                map.entry("grid-template-columns".into())
                    .or_insert_with(|| "repeat(3, 1fr)".into());
            }
            "grid-cols-4" => {
                map.entry("display".into()).or_insert_with(|| "grid".into());
                map.entry("grid-template-columns".into())
                    .or_insert_with(|| "repeat(4, 1fr)".into());
            }
            // Alignment
            "text-center" | "w3-center" => {
                map.entry("text-align".into())
                    .or_insert_with(|| "center".into());
            }
            "text-right" | "text-end" | "w3-right-align" => {
                map.entry("text-align".into())
                    .or_insert_with(|| "right".into());
            }
            "justify-center" | "justify-content-center" => {
                map.entry("justify-content".into())
                    .or_insert_with(|| "center".into());
            }
            "justify-between" | "justify-content-between" => {
                map.entry("justify-content".into())
                    .or_insert_with(|| "space-between".into());
            }
            "justify-end" | "justify-content-end" => {
                map.entry("justify-content".into())
                    .or_insert_with(|| "flex-end".into());
            }
            // Typography
            "font-bold" | "fw-bold" => {
                map.entry("font-weight".into())
                    .or_insert_with(|| "bold".into());
            }
            "italic" | "fst-italic" => {
                map.entry("font-style".into())
                    .or_insert_with(|| "italic".into());
            }
            "uppercase" | "text-uppercase" => {
                map.entry("text-transform".into())
                    .or_insert_with(|| "uppercase".into());
            }
            // W3Schools signature classes (`w3schools.com/css/default.asp`)
            "w3-example" => {
                map.entry("background-color".into())
                    .or_insert_with(|| "#e7e9eb".into());
                map.entry("padding".into()).or_insert_with(|| "16px".into());
                map.entry("border-radius".into())
                    .or_insert_with(|| "5px".into());
                map.entry("margin-bottom".into())
                    .or_insert_with(|| "16px".into());
            }
            "w3-code" => {
                map.entry("background-color".into())
                    .or_insert_with(|| "#ffffff".into());
                map.entry("border-left-color".into())
                    .or_insert_with(|| "#04aa6d".into());
                map.entry("border-left-width".into())
                    .or_insert_with(|| "4px".into());
                map.entry("padding".into()).or_insert_with(|| "12px".into());
                map.entry("font-family".into())
                    .or_insert_with(|| "consolas".into());
            }
            "w3-note" | "ws-note" | "w3-pale-yellow" => {
                map.entry("background-color".into())
                    .or_insert_with(|| "#ffffcc".into());
                map.entry("border-left-color".into())
                    .or_insert_with(|| "#ffeb3b".into());
                map.entry("border-left-width".into())
                    .or_insert_with(|| "6px".into());
                map.entry("padding".into()).or_insert_with(|| "14px".into());
            }
            "w3-info" | "ws-info" | "w3-pale-green" => {
                map.entry("background-color".into())
                    .or_insert_with(|| "#d9eee1".into());
                map.entry("border-left-color".into())
                    .or_insert_with(|| "#04aa6d".into());
                map.entry("border-left-width".into())
                    .or_insert_with(|| "6px".into());
                map.entry("padding".into()).or_insert_with(|| "14px".into());
            }
            "w3-warning" | "ws-warning" | "w3-pale-red" => {
                map.entry("background-color".into())
                    .or_insert_with(|| "#ffdddd".into());
                map.entry("border-left-color".into())
                    .or_insert_with(|| "#f44336".into());
                map.entry("border-left-width".into())
                    .or_insert_with(|| "6px".into());
                map.entry("padding".into()).or_insert_with(|| "14px".into());
            }
            "w3-green" | "ws-green" => {
                map.entry("background-color".into())
                    .or_insert_with(|| "#04aa6d".into());
                map.entry("color".into()).or_insert_with(|| "#ffffff".into());
            }
            "w3-teal" => {
                map.entry("background-color".into())
                    .or_insert_with(|| "#009688".into());
                map.entry("color".into()).or_insert_with(|| "#ffffff".into());
            }
            "w3-blue" => {
                map.entry("background-color".into())
                    .or_insert_with(|| "#2196f3".into());
                map.entry("color".into()).or_insert_with(|| "#ffffff".into());
            }
            "w3-dark-grey" | "w3-dark-gray" | "ws-black" => {
                map.entry("background-color".into())
                    .or_insert_with(|| "#282a35".into());
                map.entry("color".into()).or_insert_with(|| "#ffffff".into());
            }
            "w3-light-grey" | "w3-light-gray" | "ws-grey" => {
                map.entry("background-color".into())
                    .or_insert_with(|| "#f1f1f1".into());
                map.entry("color".into()).or_insert_with(|| "#000000".into());
            }
            "w3-btn" | "w3-button" | "ws-btn" => {
                map.entry("padding".into()).or_insert_with(|| "8px 16px".into());
                map.entry("border-radius".into())
                    .or_insert_with(|| "5px".into());
            }
            "w3-panel" => {
                map.entry("padding".into()).or_insert_with(|| "14px".into());
                map.entry("margin-bottom".into())
                    .or_insert_with(|| "16px".into());
            }
            "w3-card" | "w3-card-2" | "w3-card-4" | "shadow" | "shadow-md" | "shadow-lg" => {
                map.entry("box-shadow".into())
                    .or_insert_with(|| "0 4px 10px rgba(0,0,0,0.2)".into());
                map.entry("padding".into()).or_insert_with(|| "16px".into());
            }
            "w3-border" | "border" => {
                map.entry("border-width".into())
                    .or_insert_with(|| "1px".into());
                map.entry("border-color".into())
                    .or_insert_with(|| "#cccccc".into());
            }
            "w3-round" | "rounded" => {
                map.entry("border-radius".into())
                    .or_insert_with(|| "4px".into());
            }
            "w3-round-large" | "rounded-lg" => {
                map.entry("border-radius".into())
                    .or_insert_with(|| "8px".into());
            }
            "w3-round-xlarge" | "rounded-xl" => {
                map.entry("border-radius".into())
                    .or_insert_with(|| "16px".into());
            }
            "w3-badge" | "w3-tag" | "badge" => {
                map.entry("background-color".into())
                    .or_insert_with(|| "#282a35".into());
                map.entry("color".into()).or_insert_with(|| "#ffffff".into());
                map.entry("padding".into()).or_insert_with(|| "4px 8px".into());
                map.entry("border-radius".into())
                    .or_insert_with(|| "6px".into());
            }
            "w3-pale-blue" | "alert-info" => {
                map.entry("background-color".into())
                    .or_insert_with(|| "#ddffff".into());
                map.entry("border-left-color".into())
                    .or_insert_with(|| "#2196f3".into());
                map.entry("border-left-width".into())
                    .or_insert_with(|| "6px".into());
                map.entry("padding".into()).or_insert_with(|| "14px".into());
            }
            "alert-success" => {
                map.entry("background-color".into())
                    .or_insert_with(|| "#d1e7dd".into());
                map.entry("color".into()).or_insert_with(|| "#0f5132".into());
                map.entry("padding".into()).or_insert_with(|| "14px".into());
                map.entry("border-radius".into())
                    .or_insert_with(|| "6px".into());
            }
            "alert-danger" => {
                map.entry("background-color".into())
                    .or_insert_with(|| "#f8d7da".into());
                map.entry("color".into()).or_insert_with(|| "#842029".into());
                map.entry("padding".into()).or_insert_with(|| "14px".into());
                map.entry("border-radius".into())
                    .or_insert_with(|| "6px".into());
            }
            "btn-primary" => {
                map.entry("background-color".into())
                    .or_insert_with(|| "#0d6efd".into());
                map.entry("color".into()).or_insert_with(|| "#ffffff".into());
                map.entry("border-radius".into())
                    .or_insert_with(|| "6px".into());
            }
            _ => {}
        }
    }
}

fn apply_framework_hover_fallbacks(elem: &ElementMatchInfo, map: &mut HashMap<String, String>) {
    for cls in &elem.classes {
        match cls.as_str() {
            "w3-green" | "ws-green" => {
                map.entry("background-color".into())
                    .or_insert_with(|| "#059862".into());
                map.entry("color".into()).or_insert_with(|| "#ffffff".into());
            }
            "w3-hover-green" | "hover:bg-green-600" => {
                map.entry("background-color".into())
                    .or_insert_with(|| "#04aa6d".into());
                map.entry("color".into()).or_insert_with(|| "#ffffff".into());
            }
            "w3-hover-blue" | "hover:bg-blue-600" | "btn-primary" => {
                map.entry("background-color".into())
                    .or_insert_with(|| "#0b5ed7".into());
                map.entry("color".into()).or_insert_with(|| "#ffffff".into());
            }
            "w3-hover-black" => {
                map.entry("background-color".into())
                    .or_insert_with(|| "#000000".into());
                map.entry("color".into()).or_insert_with(|| "#ffffff".into());
            }
            "w3-hover-light-grey" | "w3-button" => {
                map.entry("background-color".into())
                    .or_insert_with(|| "#cccccc".into());
            }
            _ => {}
        }
    }
}

/// Infers a 12-column span (`1..=12`) for a child inside a CSS Grid, Flexbox row, or framework
/// `.row` / `.w3-row` container using CSS `width`/`flex-basis`, `grid-column`, or column classes!
pub fn infer_column_span_12(
    classes: &[String],
    css: &HashMap<String, String>,
    default_span: usize,
) -> usize {
    // 1. Explicit `grid-column: span N`
    if let Some(gc) = css.get("grid-column") {
        let gcl = gc.to_ascii_lowercase();
        if let Some(rest) = gcl.strip_prefix("span ") {
            if let Ok(n) = rest.trim().parse::<usize>() {
                return n.clamp(1, 12);
            }
        }
    }

    // 2. Framework column classes (Bootstrap `col-md-4`, W3.CSS `w3-third` / `l4` / `m6`, Tailwind `col-span-4` / `w-1/3`)
    let mut best_cls_span: Option<usize> = None;
    let is_w3_col = classes.iter().any(|c| c == "w3-col");
    for cls in classes {
        let c = cls.as_str();
        match c {
            "w3-half" | "w-1/2" => best_cls_span = Some(6),
            "w3-third" | "w-1/3" => best_cls_span = Some(4),
            "w3-twothird" | "w-2/3" => best_cls_span = Some(8),
            "w3-quarter" | "w-1/4" => best_cls_span = Some(3),
            "w3-threequarter" | "w-3/4" => best_cls_span = Some(9),
            _ => {
                if let Some(n_str) = c
                    .strip_prefix("col-xl-")
                    .or_else(|| c.strip_prefix("col-lg-"))
                    .or_else(|| c.strip_prefix("col-md-"))
                    .or_else(|| c.strip_prefix("col-sm-"))
                    .or_else(|| c.strip_prefix("col-span-"))
                    .or_else(|| c.strip_prefix("col-"))
                {
                    if let Ok(n) = n_str.parse::<usize>() {
                        best_cls_span = Some(n.clamp(1, 12));
                    }
                } else if is_w3_col {
                    if let Some(n_str) = c.strip_prefix('l').or_else(|| c.strip_prefix('m')) {
                        if let Ok(n) = n_str.parse::<usize>() {
                            if (1..=12).contains(&n) {
                                best_cls_span = Some(n);
                            }
                        }
                    }
                }
            }
        }
    }
    if let Some(s) = best_cls_span {
        return s;
    }

    // 3. CSS percentage `width` or `flex-basis`
    for prop in ["flex-basis", "width"] {
        if let Some(w_raw) = css.get(prop) {
            let wt = w_raw.trim();
            if let Some(pct_str) = wt.strip_suffix('%') {
                if let Ok(pct) = pct_str.trim().parse::<f32>() {
                    if pct > 5.0_f32 && pct <= 100.0_f32 {
                        return ((pct / 100.0_f32) * 12.0_f32).round().clamp(1.0_f32, 12.0_f32)
                            as usize;
                    }
                }
            }
        }
    }

    default_span.clamp(1, 12)
}

/// Parses CSS `grid-template-columns` (e.g. `repeat(3, 1fr)`, `240px 1fr`, `1fr 2fr 1fr`,
/// `repeat(auto-fill, minmax(220px, 1fr))`) into a sequence of 12-column spans!
pub fn parse_grid_template_spans(raw: &str) -> Option<Vec<usize>> {
    let s = raw.trim().to_ascii_lowercase();
    if s.is_empty() || s == "none" {
        return None;
    }

    if let Some(inner) = s.strip_prefix("repeat(").and_then(|r| r.strip_suffix(')')) {
        if let Some((count_part, track_part)) = split_first_top_level_comma(inner) {
            let cp = count_part.trim();
            if cp == "auto-fill" || cp == "auto-fit" {
                // Extract `minmax(250px, 1fr)` minimum track width if present
                let min_px = if let Some(mm_idx) = track_part.find("minmax(") {
                    let after = &track_part[mm_idx + 7..];
                    after
                        .split(',')
                        .next()
                        .and_then(|p| parse_css_px(p, 16.0_f32, VIEWPORT_WIDTH_PX))
                        .unwrap_or(260.0_f32)
                } else {
                    parse_css_px(track_part, 16.0_f32, VIEWPORT_WIDTH_PX).unwrap_or(260.0_f32)
                };
                let cols = ((1060.0_f32 / min_px.max(120.0_f32)).floor() as usize).clamp(2, 6);
                let span = (12 / cols).max(2);
                return Some(vec![span; cols]);
            }
            if let Ok(n) = cp.parse::<usize>() {
                if (2..=12).contains(&n) {
                    let span = (12 / n).max(1);
                    return Some(vec![span; n]);
                }
            }
        }
    }

    // Space-separated tracks outside parentheses (e.g. `250px 1fr`, `1fr 1fr 1fr`, `25% 50% 25%`)
    let mut tracks = Vec::new();
    let mut cur = String::new();
    let mut depth = 0i32;
    for ch in s.chars() {
        match ch {
            '(' => {
                depth += 1;
                cur.push(ch);
            }
            ')' => {
                depth = (depth - 1).max(0);
                cur.push(ch);
            }
            c if c.is_whitespace() && depth == 0 => {
                if !cur.trim().is_empty() {
                    tracks.push(cur.trim().to_string());
                    cur.clear();
                }
            }
            _ => cur.push(ch),
        }
    }
    if !cur.trim().is_empty() {
        tracks.push(cur.trim().to_string());
    }
    if tracks.len() < 2 || tracks.len() > 12 {
        return None;
    }

    let mut weights: Vec<f32> = Vec::with_capacity(tracks.len());
    for tr in &tracks {
        if let Some(fr_s) = tr.strip_suffix("fr") {
            weights.push(fr_s.trim().parse::<f32>().unwrap_or(1.0_f32).max(0.2_f32));
        } else if let Some(inner_mm) = tr.strip_prefix("minmax(").and_then(|r| r.strip_suffix(')')) {
            let parts = split_top_level_commas(inner_mm);
            let min_part = parts.first().copied().unwrap_or("").trim();
            let max_part = parts.get(1).copied().unwrap_or("").trim();
            if let Some(fr_s) = max_part.strip_suffix("fr") {
                weights.push(fr_s.trim().parse::<f32>().unwrap_or(1.0_f32).max(0.2_f32));
            } else if let Some(max_px) = parse_css_px(max_part, 16.0_f32, 1060.0_f32) {
                weights.push((max_px / 320.0_f32).clamp(0.15_f32, 8.0_f32));
            } else if let Some(min_px) = parse_css_px(min_part, 16.0_f32, 1060.0_f32) {
                weights.push((min_px / 320.0_f32).clamp(0.15_f32, 8.0_f32));
            } else {
                weights.push(1.0_f32);
            }
        } else if let Some(px) = parse_css_px(tr, 16.0_f32, 1060.0_f32) {
            weights.push((px / 320.0_f32).clamp(0.2_f32, 8.0_f32));
        } else {
            weights.push(1.0_f32);
        }
    }
    let sum: f32 = weights.iter().sum();
    if sum <= 0.0_f32 {
        return None;
    }
    let mut spans: Vec<usize> = weights
        .iter()
        .map(|w| ((w / sum) * 12.0_f32).round().clamp(1.0_f32, 11.0_f32) as usize)
        .collect();
    let s_total: usize = spans.iter().sum();
    if s_total != 12 && !spans.is_empty() {
        if let Some(last) = spans.last_mut() {
            if s_total < 12 {
                *last += 12 - s_total;
            } else if *last > s_total - 12 {
                *last -= s_total - 12;
            }
        }
    }
    Some(spans)
}
