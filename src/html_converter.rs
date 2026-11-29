use crate::css::{
    color_to_css_string, extract_css_colors, infer_column_span_12, parse_css_color, parse_css_px,
    parse_grid_template_spans, CssStylesheet, ElementMatchInfo, SimpleElementSig,
};
use crate::fonts::normalize_font_name;
use crate::image_cache::{
    decode_and_recode_bytes_to_temp, cache_path_for_source, is_known_1x1_spacer_uri,
    recode_data_uri_to_temp_file, unescape_js_image_string,
};
use eframe::egui::Color32;
use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::path::Path;
use std::time::Duration;
use url::Url;

const CSS_FETCH_USER_AGENT: &str =
    "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

#[derive(Debug, Clone)]
enum HtmlDomNode {
    Element {
        tag: String,
        attrs: Vec<(String, String)>,
        children: Vec<HtmlDomNode>,
    },
    Text(String),
}

const VOID_TAGS: &[&str] = &[
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param", "source",
    "track", "wbr",
];

fn fetch_stylesheets_parallel(hrefs: &[String], base: Option<&Url>, max_count: usize) -> Vec<String> {
    let resolved_urls: Vec<String> = hrefs
        .iter()
        .take(max_count)
        .map(|h| resolve_url_against_base(h, base))
        .filter(|u| !u.is_empty())
        .collect();

    if resolved_urls.is_empty() {
        return Vec::new();
    }

    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_millis(1500))
        .timeout_read(Duration::from_millis(2000))
        .max_idle_connections(8)
        .max_idle_connections_per_host(4)
        .build();

    let mut slots: Vec<Option<String>> = vec![None; resolved_urls.len()];
    std::thread::scope(|s| {
        let mut handles = Vec::with_capacity(resolved_urls.len());
        for (idx, resolved) in resolved_urls.iter().enumerate() {
            let url_clone = resolved.clone();
            let agent_clone = agent.clone();
            handles.push((
                idx,
                s.spawn(move || fetch_single_stylesheet(&agent_clone, &url_clone)),
            ));
        }
        for (idx, handle) in handles {
            if let Ok(opt_css) = handle.join() {
                slots[idx] = opt_css;
            }
        }
    });

    slots.into_iter().flatten().collect()
}

fn fetch_single_stylesheet(agent: &ureq::Agent, resolved: &str) -> Option<String> {
    let raw_css = if resolved.starts_with("http://") || resolved.starts_with("https://") {
        let resp = agent
            .get(resolved)
            .set("User-Agent", CSS_FETCH_USER_AGENT)
            .set("Accept", "text/css,*/*;q=0.1")
            .set("Accept-Language", "en-GB,en-US;q=0.9,en;q=0.8")
            .call()
            .ok()?;
        let mut bytes = Vec::new();
        resp.into_reader()
            .take(512 * 1024)
            .read_to_end(&mut bytes)
            .ok()?;
        Some(String::from_utf8_lossy(&bytes).into_owned())
    } else if let Some(rest) = resolved.strip_prefix("file://") {
        let path_str = rest.replace("%20", " ");
        std::fs::read(Path::new(&path_str))
            .ok()
            .map(|b| String::from_utf8_lossy(&b).into_owned())
    } else {
        std::fs::read(Path::new(resolved))
            .ok()
            .map(|b| String::from_utf8_lossy(&b).into_owned())
    }?;

    if let Ok(sheet_base) = Url::parse(resolved) {
        Some(rewrite_css_relative_urls(&raw_css, &sheet_base))
    } else {
        Some(raw_css)
    }
}

/// Resolves relative `url(...)` references inside an external stylesheet against the stylesheet's
/// own URL (per W3C CSS Values & Units spec), so `url(../img/logo.svg)` inside `/static/css/all.css`
/// resolves to `/static/img/logo.svg` rather than against the HTML document's sub-path!
fn rewrite_css_relative_urls(css: &str, sheet_base: &Url) -> String {
    let bytes = css.as_bytes();
    let mut out = String::with_capacity(css.len() + 128);
    let mut i = 0usize;
    let mut last_copied = 0usize;

    while i + 4 <= bytes.len() {
        if bytes[i..i + 4].eq_ignore_ascii_case(b"url(")
            && (i == 0
                || !(bytes[i - 1].is_ascii_alphanumeric()
                    || bytes[i - 1] == b'-'
                    || bytes[i - 1] == b'_'))
        {
            let inner_start = i + 4;
            let mut p = inner_start;
            while p < bytes.len() && bytes[p].is_ascii_whitespace() {
                p += 1;
            }
            if p < bytes.len() {
                let quote = if bytes[p] == b'\'' || bytes[p] == b'"' {
                    let q = bytes[p];
                    p += 1;
                    Some(q)
                } else {
                    None
                };
                let val_start = p;
                let mut close_paren: Option<usize> = None;
                let mut val_end = p;
                if let Some(q) = quote {
                    while p < bytes.len() && bytes[p] != q {
                        if bytes[p] == b'\\' && p + 1 < bytes.len() {
                            p += 2;
                        } else {
                            p += 1;
                        }
                    }
                    val_end = p;
                    if p < bytes.len() && bytes[p] == q {
                        p += 1;
                        while p < bytes.len() && bytes[p].is_ascii_whitespace() {
                            p += 1;
                        }
                        if p < bytes.len() && bytes[p] == b')' {
                            close_paren = Some(p);
                        }
                    }
                } else {
                    while p < bytes.len() && bytes[p] != b')' {
                        p += 1;
                    }
                    if p < bytes.len() && bytes[p] == b')' {
                        val_end = p;
                        close_paren = Some(p);
                    }
                }

                if let Some(cp) = close_paren {
                    let raw_u = css[val_start..val_end].trim();
                    let needs_resolve = !raw_u.is_empty()
                        && !raw_u.starts_with("data:")
                        && !raw_u.starts_with('#')
                        && !raw_u.starts_with("http://")
                        && !raw_u.starts_with("https://")
                        && !raw_u.starts_with("file://");
                    if needs_resolve {
                        let resolved = resolve_url_against_base(raw_u, Some(sheet_base));
                        out.push_str(&css[last_copied..inner_start]);
                        out.push('"');
                        out.push_str(&resolved.replace('"', "%22"));
                        out.push_str("\")");
                        i = cp + 1;
                        last_copied = i;
                        continue;
                    }
                    i = cp + 1;
                    continue;
                }
            }
        }
        i += 1;
    }

    if last_copied == 0 {
        css.to_string()
    } else {
        out.push_str(&css[last_copied..]);
        out
    }
}

fn color_luminance(c: Color32) -> f32 {
    0.299_f32 * (c.r() as f32) + 0.587_f32 * (c.g() as f32) + 0.114_f32 * (c.b() as f32)
}

fn color_to_hex(c: Color32) -> String {
    color_to_css_string(c)
}

pub fn looks_like_html(raw: &str) -> bool {
    let trimmed = raw.trim_start_matches('\u{feff}').trim_start();
    if trimmed.starts_with("space ") || trimmed.starts_with("space\"") {
        return false;
    }
    if !trimmed.starts_with('<') {
        return false;
    }
    let lower: String = trimmed.chars().take(160).collect::<String>().to_ascii_lowercase();
    if lower.starts_with("<!doctype") || lower.starts_with("<!--") || lower.starts_with("<?xml") {
        return true;
    }
    let after_lt = lower.trim_start_matches('<');
    let tag_name: String = after_lt
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric())
        .collect();
    !tag_name.is_empty()
}

pub fn resolve_url_against_base(raw_url: &str, base: Option<&Url>) -> String {
    let s = raw_url.trim();
    if s.is_empty()
        || s.starts_with("data:")
        || s.starts_with("space://")
        || s.starts_with("mailto:")
        || s.starts_with("javascript:")
        || s.starts_with('#')
    {
        return s.to_string();
    }
    if s.starts_with("http://") || s.starts_with("https://") || s.starts_with("file://") {
        return s.to_string();
    }
    if s.starts_with("//") {
        let scheme = base.map(|b| b.scheme()).unwrap_or("https");
        return format!("{}:{}", scheme, s);
    }
    if let Some(b) = base {
        if let Ok(joined) = b.join(s) {
            return joined.to_string();
        }
    }
    s.to_string()
}

/// Splits an HTML `srcset` attribute into `(url, optional_descriptor)` pairs without breaking
/// URLs that contain commas inside query/path transforms (e.g. `?auto=format,compress&w=1200 1200w`
/// or Cloudinary `/c_scale,w_800/photo.jpg 800w`)!
fn split_srcset_candidates(srcset: &str) -> Vec<(&str, Option<&str>)> {
    let mut out = Vec::new();
    let bytes = srcset.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;

    while i < len {
        while i < len && (bytes[i].is_ascii_whitespace() || bytes[i] == b',') {
            i += 1;
        }
        if i >= len {
            break;
        }

        let url_start = i;
        if srcset[url_start..].to_ascii_lowercase().starts_with("data:") {
            // Skip inline data URI candidate up to whitespace + descriptor or next `, http` / `, /`
            while i < len && !bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            while i < len && bytes[i] != b',' {
                i += 1;
            }
            continue;
        }

        // Read URL until whitespace, OR until a `,` that separates a descriptor-less URL
        // (i.e. `,` followed by whitespace, or at the very end of the string).
        while i < len {
            let b = bytes[i];
            if b.is_ascii_whitespace() {
                break;
            }
            if b == b',' {
                let next_is_sep = i + 1 >= len || bytes[i + 1].is_ascii_whitespace();
                if next_is_sep {
                    break;
                }
            }
            i += 1;
        }
        let url_tok = &srcset[url_start..i];

        while i < len && bytes[i].is_ascii_whitespace() {
            i += 1;
        }

        let desc_opt = if i < len && bytes[i] != b',' {
            let d_start = i;
            while i < len && bytes[i] != b',' {
                i += 1;
            }
            let d = srcset[d_start..i].trim();
            if d.is_empty() { None } else { Some(d) }
        } else {
            None
        };

        if i < len && bytes[i] == b',' {
            i += 1;
        }

        if !url_tok.is_empty() {
            out.push((url_tok, desc_opt));
        }
    }

    out
}

fn pick_best_srcset_candidate_scored(srcset: &str) -> Option<(String, f32)> {
    let mut best_url: Option<String> = None;
    let mut best_score: f32 = -1.0_f32;

    for (url_tok, desc_opt) in split_srcset_candidates(srcset) {
        if url_tok.is_empty() || is_known_1x1_spacer_uri(url_tok) {
            continue;
        }
        let desc = desc_opt
            .and_then(|d| d.split_whitespace().next())
            .unwrap_or("1x")
            .to_ascii_lowercase();
        let score = if let Some(w_str) = desc.strip_suffix('w') {
            let w = w_str.parse::<f32>().unwrap_or(400.0_f32);
            // Prefer crisp 480px..1280px images over gigantic 4000px raw masters or tiny 32px icons
            if w <= 1280.0_f32 {
                w
            } else {
                1280.0_f32 - (w - 1280.0_f32) * 0.1_f32
            }
        } else if let Some(x_str) = desc.strip_suffix('x') {
            x_str.parse::<f32>().unwrap_or(1.0_f32).min(3.0_f32) * 480.0_f32
        } else {
            300.0_f32
        };

        if score >= best_score {
            best_score = score;
            best_url = Some(url_tok.to_string());
        }
    }
    best_url.map(|u| (u, best_score))
}

#[allow(dead_code)]
fn pick_best_srcset_candidate(srcset: &str) -> Option<String> {
    pick_best_srcset_candidate_scored(srcset).map(|(u, _)| u)
}

/// Normalizes an image URL and immediately transcodes ("recodes") any inline `data:image/...` URI
/// into a clean `.png` file inside `temp_media_cache_dir()`!
/// Returns `None` for 1x1 tracking spacers or empty/javascript pseudo-URLs.
fn normalize_and_recode_image_src(raw_src: &str, base: Option<&Url>) -> Option<String> {
    let unescaped = unescape_js_image_string(raw_src);
    let trimmed = unescaped.trim().trim_matches('"').trim_matches('\'').trim();
    if trimmed.is_empty()
        || trimmed.starts_with("javascript:")
        || trimmed.eq_ignore_ascii_case("about:blank")
        || is_known_1x1_spacer_uri(trimmed)
    {
        return None;
    }

    let lower_head: String = trimmed.chars().take(16).collect::<String>().to_ascii_lowercase();
    if lower_head.starts_with("data:") {
        return recode_data_uri_to_temp_file(trimmed).map(|p| p.display().to_string());
    }

    Some(resolve_url_against_base(trimmed, base))
}

fn extract_best_image_src(
    attrs: &[(String, String)],
    children: &[HtmlDomNode],
    base: Option<&Url>,
    deferred_map: &HashMap<String, String>,
) -> Option<String> {
    let get_attr = |name: &str| -> Option<&str> {
        attrs
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    };

    // 1. Check Google Search / dynamic JS deferred `<script>` base64 map by element `id` or `data-iid`
    for id_attr in ["id", "data-iid", "data-deferred-id", "name"] {
        if let Some(elem_id) = get_attr(id_attr) {
            if let Some(def_uri) = deferred_map.get(elem_id.trim()) {
                if let Some(recoded) = normalize_and_recode_image_src(def_uri, base) {
                    return Some(recoded);
                }
            }
        }
    }

    // 2. If `srcset` / `data-srcset` offers a crisp high-res candidate (`>= 640w` / `2x`) while `src`
    //    is absent, a spacer, or a low-res blur/thumbnail placeholder, prefer `srcset`!
    let raw_src_opt = get_attr("src");
    let src_is_real = raw_src_opt
        .map(|s| !s.trim().is_empty() && !is_known_1x1_spacer_uri(s))
        .unwrap_or(false);
    let src_looks_lowres = raw_src_opt
        .map(|s| {
            let sl = s.to_ascii_lowercase();
            sl.contains("placeholder")
                || sl.contains("blur")
                || sl.contains("lazy")
                || sl.contains("1x1")
                || sl.contains("thumb")
                || sl.contains("w=50")
                || sl.contains("w=100")
                || sl.contains("w=150")
                || sl.contains("-150x")
                || sl.contains("_150x")
        })
        .unwrap_or(false);

    if !src_is_real || src_looks_lowres {
        for key in ["srcset", "data-srcset", "imagesrcset"] {
            if let Some(ss) = get_attr(key) {
                if let Some((best, score)) = pick_best_srcset_candidate_scored(ss) {
                    if score >= 480.0_f32 || !src_is_real {
                        if let Some(norm) = normalize_and_recode_image_src(&best, base) {
                            return Some(norm);
                        }
                    }
                }
            }
        }
    }

    if src_is_real && !src_looks_lowres {
        if let Some(s) = raw_src_opt {
            if let Some(norm) = normalize_and_recode_image_src(s, base) {
                return Some(norm);
            }
        }
    }

    for key in [
        "data-src",
        "data-iurl",
        "data-iml",
        "data-thumb",
        "data-thumb-url",
        "data-thumbnail",
        "data-lazy-src",
        "data-lazy",
        "data-original",
        "data-url",
        "data-hi-res-src",
        "data-full-src",
        "data-image",
        "data-bg",
        "data-pin-media",
        "poster",
    ] {
        if let Some(val) = get_attr(key) {
            if let Some(norm) = normalize_and_recode_image_src(val, base) {
                return Some(norm);
            }
        }
    }

    for key in ["srcset", "data-srcset", "imagesrcset"] {
        if let Some(ss) = get_attr(key) {
            if let Some(best) = pick_best_srcset_candidate(ss) {
                if let Some(norm) = normalize_and_recode_image_src(&best, base) {
                    return Some(norm);
                }
            }
        }
    }

    // 3. Check `<picture>` child `<source>` / `<img>` elements
    for child in children {
        if let HtmlDomNode::Element {
            tag,
            attrs: cattrs,
            children: cchildren,
        } = child
        {
            if tag == "source" || tag == "img" {
                if let Some(found) = extract_best_image_src(cattrs, cchildren, base, deferred_map) {
                    return Some(found);
                }
            }
        }
    }

    None
}

/// Scans `<script>` blocks for deferred thumbnail image payloads used by Google Search / Google Images
/// (`var s='data:image/jpeg;base64,...';var ii=['dimg_1'];_setImagesSrc(ii,s);` or
/// `_setImagesSrc(['dimg_1'], 'data:image/...')` or JSON `"dimg_1":"data:image/..."`).
fn extract_script_deferred_images(nodes: &[HtmlDomNode], map: &mut HashMap<String, String>) {
    for node in nodes {
        if let HtmlDomNode::Element { tag, children, .. } = node {
            if tag == "script" {
                for ch in children {
                    if let HtmlDomNode::Text(js) = ch {
                        scan_js_for_deferred_data_images(js, map);
                    }
                }
            } else {
                extract_script_deferred_images(children, map);
            }
        }
    }
}

fn scan_js_for_deferred_data_images(js: &str, map: &mut HashMap<String, String>) {
    if !js.contains("data:image/") {
        return;
    }

    let mut search_from = 0usize;
    while let Some(rel_idx) = js[search_from..].find("data:image/") {
        let uri_start = search_from + rel_idx;
        if uri_start == 0 {
            search_from = uri_start + 11;
            continue;
        }
        let quote_byte = js.as_bytes()[uri_start - 1];
        if quote_byte != b'\'' && quote_byte != b'"' {
            search_from = uri_start + 11;
            continue;
        }
        let quote_ch = quote_byte as char;

        // Find unescaped closing quote
        let after_start = &js[uri_start..];
        let mut end_off = None;
        let mut escaped = false;
        for (off, ch) in after_start.char_indices() {
            if escaped {
                escaped = false;
                continue;
            }
            if ch == '\\' {
                escaped = true;
                continue;
            }
            if ch == quote_ch {
                end_off = Some(off);
                break;
            }
        }

        let Some(uri_len) = end_off else {
            break;
        };
        let raw_data_uri = &after_start[..uri_len];
        let uri_end = uri_start + uri_len;
        search_from = (uri_end + 1).min(js.len());

        if is_known_1x1_spacer_uri(raw_data_uri) {
            continue;
        }

        // Look in the surrounding window `[uri_start - 260 .. uri_end + 260]` for target image IDs:
        // e.g. `['dimg_1','dimg_2']`, `ii=['_abc1']`, or `"dimg_1":"data:image/..."`
        let before_start = floor_char_boundary(js, uri_start.saturating_sub(260));
        let after_end = ceil_char_boundary(js, (uri_end + 260).min(js.len()));
        let before_win = &js[before_start..uri_start.saturating_sub(1)];
        let after_win = &js[(uri_end + 1).min(after_end)..after_end];

        let mut ids = Vec::new();
        // Prefer bracketed array right after (`var s='data:...';var ii=['dimg_1'];`) or right before (`_setImagesSrc(['dimg_1'],'data:...')`)
        extract_bracketed_ids(after_win, true, &mut ids);
        if ids.is_empty() {
            extract_bracketed_ids(before_win, false, &mut ids);
        }
        if ids.is_empty() {
            // Check `"id_name":"data:image/..."` key right before the data URI
            if let Some(key_id) = extract_preceding_json_key(before_win) {
                ids.push(key_id);
            }
        }

        if !ids.is_empty() {
            let unescaped_uri = unescape_js_image_string(raw_data_uri);
            for id in ids {
                map.insert(id, unescaped_uri.clone());
            }
        }
    }
}

fn floor_char_boundary(s: &str, mut idx: usize) -> usize {
    idx = idx.min(s.len());
    while idx > 0 && !s.is_char_boundary(idx) {
        idx -= 1;
    }
    idx
}

fn ceil_char_boundary(s: &str, mut idx: usize) -> usize {
    idx = idx.min(s.len());
    while idx < s.len() && !s.is_char_boundary(idx) {
        idx += 1;
    }
    idx
}

fn extract_bracketed_ids(window: &str, first_match: bool, out: &mut Vec<String>) {
    let opt_pos = if first_match {
        window.find('[')
    } else {
        window.rfind('[')
    };
    let Some(open_b) = opt_pos else {
        return;
    };
    let after = &window[open_b + 1..];
    let Some(close_b) = after.find(']') else {
        return;
    };
    let inside = &after[..close_b];
    for item in inside.split(',') {
        let clean = item.trim().trim_matches('\'').trim_matches('"').trim();
        if !clean.is_empty()
            && clean.len() <= 64
            && !clean.starts_with("data:")
            && clean
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == ':')
        {
            out.push(clean.to_string());
        }
    }
}

fn extract_preceding_json_key(before_win: &str) -> Option<String> {
    let trimmed = before_win.trim_end();
    let without_sep = trimmed.strip_suffix(':').or_else(|| trimmed.strip_suffix(','))?.trim_end();
    let q = without_sep.chars().last()?;
    if q != '\'' && q != '"' {
        return None;
    }
    let body = &without_sep[..without_sep.len() - 1];
    let start_q = body.rfind(q)?;
    let cand = body[start_q + 1..].trim();
    if !cand.is_empty()
        && cand.len() <= 64
        && !matches!(cand, "src" | "url" | "image" | "data" | "s")
        && cand
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        Some(cand.to_string())
    } else {
        None
    }
}

fn extract_css_url(val: &str) -> Option<String> {
    let lower = val.to_ascii_lowercase();
    let idx = lower.find("url(")?;
    let rest = &val[idx + 4..];
    let end = rest.find(')')?;
    let inside = rest[..end].trim().trim_matches('"').trim_matches('\'');
    if inside.is_empty() {
        None
    } else {
        Some(inside.to_string())
    }
}

pub fn decode_html_entities(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after_amp = &rest[amp + 1..];
        if let Some(semi) = after_amp.find(';') {
            if semi <= 12 {
                let entity = &after_amp[..semi];
                let decoded = match entity {
                    "amp" => Some("&".to_string()),
                    "lt" => Some("<".to_string()),
                    "gt" => Some(">".to_string()),
                    "quot" => Some("\"".to_string()),
                    "apos" | "#39" => Some("'".to_string()),
                    "nbsp" => Some(" ".to_string()),
                    "copy" => Some("©".to_string()),
                    "reg" => Some("®".to_string()),
                    "trade" => Some("™".to_string()),
                    "mdash" => Some("—".to_string()),
                    "ndash" => Some("–".to_string()),
                    "hellip" => Some("…".to_string()),
                    "bull" => Some("•".to_string()),
                    "rarr" => Some("→".to_string()),
                    "larr" => Some("←".to_string()),
                    "times" => Some("×".to_string()),
                    "raquo" => Some("»".to_string()),
                    "laquo" => Some("«".to_string()),
                    "rsaquo" => Some("›".to_string()),
                    "lsaquo" => Some("‹".to_string()),
                    "lsquo" => Some("‘".to_string()),
                    "rsquo" => Some("’".to_string()),
                    "ldquo" => Some("“".to_string()),
                    "rdquo" => Some("”".to_string()),
                    "middot" => Some("·".to_string()),
                    "deg" => Some("°".to_string()),
                    "euro" => Some("€".to_string()),
                    "pound" => Some("£".to_string()),
                    "yen" => Some("¥".to_string()),
                    "cent" => Some("¢".to_string()),
                    "sect" => Some("§".to_string()),
                    "para" => Some("¶".to_string()),
                    "plusmn" => Some("±".to_string()),
                    "divide" => Some("÷".to_string()),
                    "uarr" => Some("↑".to_string()),
                    "darr" => Some("↓".to_string()),
                    _ if entity.starts_with("#x") || entity.starts_with("#X") => {
                        u32::from_str_radix(&entity[2..], 16)
                            .ok()
                            .and_then(char::from_u32)
                            .map(|c| c.to_string())
                    }
                    _ if entity.starts_with('#') => entity[1..]
                        .parse::<u32>()
                        .ok()
                        .and_then(char::from_u32)
                        .map(|c| c.to_string()),
                    _ => None,
                };
                if let Some(rep) = decoded {
                    out.push_str(&rep);
                    rest = &after_amp[semi + 1..];
                    continue;
                }
            }
        }
        out.push('&');
        rest = after_amp;
    }
    out.push_str(rest);
    out
}

fn escape_sml_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\r' => {}
            '\n' => out.push_str("\\n"),
            '\t' => out.push(' '),
            other => out.push(other),
        }
    }
    out
}

fn collapse_ws(s: &str) -> String {
    let mut out = String::new();
    let mut prev_ws = false;
    for ch in s.chars() {
        if ch.is_whitespace() {
            if !prev_ws {
                out.push(' ');
                prev_ws = true;
            }
        } else {
            out.push(ch);
            prev_ws = false;
        }
    }
    out.trim().to_string()
}

fn find_ascii_case_insensitive(haystack: &str, needle_lower: &str) -> Option<usize> {
    let hb = haystack.as_bytes();
    let nb = needle_lower.as_bytes();
    if nb.is_empty() {
        return Some(0);
    }
    if hb.len() < nb.len() {
        return None;
    }
    let first_lo = nb[0];
    let first_hi = first_lo.to_ascii_uppercase();
    let limit = hb.len() - nb.len();
    let mut i = 0usize;
    while i <= limit {
        let b = hb[i];
        if b == first_lo || b == first_hi {
            if hb[i + 1..i + nb.len()]
                .iter()
                .zip(&nb[1..])
                .all(|(h, n)| h.to_ascii_lowercase() == *n)
            {
                return Some(i);
            }
        }
        i += 1;
    }
    None
}

const MAX_HTML_INPUT_BYTES: usize = 2 * 1024 * 1024;
const MAX_DOM_DEPTH: usize = 48;
const MAX_DOM_NODES: usize = 10_000;
const MAX_SML_EMIT_BYTES: usize = 750_000;
const MAX_EMITTED_NODES: usize = 2_500;
const MAX_SVG_RECODES: usize = 24;
const MAX_TRANSLATE_DURATION_MS: u128 = 3500;

struct HtmlTokenizer<'a> {
    src: &'a str,
    pos: usize,
    depth: usize,
    node_count: usize,
}

impl<'a> HtmlTokenizer<'a> {
    fn new(src: &'a str) -> Self {
        Self {
            src,
            pos: 0,
            depth: 0,
            node_count: 0,
        }
    }

    fn parse_nodes(&mut self, stop_tag: Option<&str>) -> Vec<HtmlDomNode> {
        let mut nodes = Vec::new();
        if self.depth >= MAX_DOM_DEPTH || self.node_count >= MAX_DOM_NODES {
            return nodes;
        }

        while self.pos < self.src.len() {
            if self.node_count >= MAX_DOM_NODES {
                self.pos = self.src.len();
                break;
            }
            let rem = &self.src[self.pos..];
            if rem.starts_with("<!--") {
                if let Some(end) = rem.find("-->") {
                    self.pos += end + 3;
                } else {
                    self.pos = self.src.len();
                }
                continue;
            }
            if rem.len() >= 2 && (rem.starts_with("<!") || rem.starts_with("<?")) {
                if let Some(end) = rem.find('>') {
                    self.pos += end + 1;
                } else {
                    self.pos = self.src.len();
                }
                continue;
            }
            if rem.starts_with("</") {
                let after = &rem[2..];
                let end_gt = after.find('>').unwrap_or(after.len());
                let close_name = after[..end_gt]
                    .split_whitespace()
                    .next()
                    .unwrap_or("")
                    .to_ascii_lowercase();
                if let Some(expected) = stop_tag {
                    if close_name == expected {
                        self.pos += 2 + end_gt + usize::from(end_gt < after.len());
                        break;
                    }
                    if matches!(
                        close_name.as_str(),
                        "ul" | "ol" | "dl" | "table" | "thead" | "tbody" | "tfoot" | "tr"
                            | "select" | "body" | "html" | "div" | "section" | "article" | "form"
                            | "main" | "header" | "footer" | "nav" | "aside" | "figure"
                    ) && expected != close_name
                    {
                        break;
                    }
                }
                self.pos += 2 + end_gt + usize::from(end_gt < after.len());
                continue;
            }
            if rem.starts_with('<') {
                if let Some(peek_tag) = self.peek_open_tag_name() {
                    if let Some(curr) = stop_tag {
                        let should_auto_close = (curr == "li" && peek_tag == "li")
                            || ((curr == "dt" || curr == "dd")
                                && (peek_tag == "dt" || peek_tag == "dd"))
                            || ((curr == "td" || curr == "th")
                                && (peek_tag == "td" || peek_tag == "th" || peek_tag == "tr"))
                            || (curr == "tr" && peek_tag == "tr")
                            || (curr == "p"
                                && matches!(
                                    peek_tag.as_str(),
                                    "p" | "div" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "ul"
                                        | "ol" | "table" | "section" | "article" | "blockquote"
                                        | "pre" | "hr" | "form"
                                ))
                            || (curr == "option"
                                && (peek_tag == "option" || peek_tag == "optgroup"));
                        if should_auto_close {
                            break;
                        }
                    }
                }

                if let Some((tag, attrs, self_closing)) = self.consume_open_tag() {
                    if matches!(tag.as_str(), "script" | "style" | "svg" | "template") {
                        let raw_inner = self.consume_until_closing_tag(&tag);
                        nodes.push(HtmlDomNode::Element {
                            tag,
                            attrs,
                            children: vec![HtmlDomNode::Text(raw_inner)],
                        });
                        continue;
                    }
                    if tag == "noscript" && !self_closing {
                        let raw_inner = self.consume_until_closing_tag("noscript");
                        let unescaped_inner = if raw_inner.contains("&lt;") {
                            decode_html_entities(&raw_inner)
                        } else {
                            raw_inner
                        };
                        if unescaped_inner.to_ascii_lowercase().contains("<img") {
                            let mut sub_tok = HtmlTokenizer::new(&unescaped_inner);
                            let sub_children = sub_tok.parse_nodes(None);
                            nodes.push(HtmlDomNode::Element {
                                tag,
                                attrs,
                                children: sub_children,
                            });
                        }
                        continue;
                    }

                    self.node_count += 1;
                    let is_void = self_closing || VOID_TAGS.contains(&tag.as_str());
                    let children = if is_void || self.depth + 1 >= MAX_DOM_DEPTH || self.node_count >= MAX_DOM_NODES {
                        Vec::new()
                    } else {
                        self.depth += 1;
                        let parsed = self.parse_nodes(Some(&tag));
                        self.depth -= 1;
                        parsed
                    };
                    nodes.push(HtmlDomNode::Element {
                        tag,
                        attrs,
                        children,
                    });
                    continue;
                } else {
                    let step = self.src[self.pos..]
                        .chars()
                        .next()
                        .map(|c| c.len_utf8())
                        .unwrap_or(1);
                    self.pos += step;
                    continue;
                }
            }

            let next_lt = rem.find('<').unwrap_or(rem.len());
            let txt = decode_html_entities(&rem[..next_lt]);
            if !txt.is_empty() {
                nodes.push(HtmlDomNode::Text(txt));
            }
            self.pos += next_lt;
        }

        nodes
    }

    fn peek_open_tag_name(&self) -> Option<String> {
        let rem = &self.src[self.pos..];
        if !rem.starts_with('<')
            || rem.starts_with("</")
            || rem.starts_with("<!")
            || rem.starts_with("<?")
        {
            return None;
        }
        let inner = &rem[1..];
        let name: String = inner
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == ':')
            .collect();
        if name.is_empty() {
            None
        } else {
            Some(name.to_ascii_lowercase())
        }
    }

    fn consume_until_closing_tag(&mut self, tag: &str) -> String {
        let start = self.pos;
        let needle = format!("</{}", tag.to_ascii_lowercase());
        if let Some(idx) = find_ascii_case_insensitive(&self.src[self.pos..], &needle) {
            let content = self.src[start..start + idx].to_string();
            self.pos += idx;
            if let Some(gt) = self.src[self.pos..].find('>') {
                self.pos += gt + 1;
            } else {
                self.pos = self.src.len();
            }
            content
        } else {
            let content = self.src[start..].to_string();
            self.pos = self.src.len();
            content
        }
    }

    fn consume_open_tag(&mut self) -> Option<(String, Vec<(String, String)>, bool)> {
        let rem = &self.src[self.pos..];
        if !rem.starts_with('<') {
            return None;
        }
        self.pos += 1;
        let tag_start = self.pos;
        while let Some(c) = self.src[self.pos..].chars().next() {
            if c.is_ascii_alphanumeric() || c == '-' || c == ':' {
                self.pos += c.len_utf8();
            } else {
                break;
            }
        }
        if self.pos == tag_start {
            return None;
        }
        let tag = self.src[tag_start..self.pos].to_ascii_lowercase();
        let mut attrs = Vec::new();
        let mut self_closing = false;

        while self.pos < self.src.len() {
            while let Some(c) = self.src[self.pos..].chars().next() {
                if c.is_whitespace() {
                    self.pos += c.len_utf8();
                } else {
                    break;
                }
            }
            if self.pos >= self.src.len() {
                break;
            }
            if self.src[self.pos..].starts_with("/>") {
                self_closing = true;
                self.pos += 2;
                break;
            }
            if self.src[self.pos..].starts_with('>') {
                self.pos += 1;
                break;
            }

            let attr_start = self.pos;
            while let Some(c) = self.src[self.pos..].chars().next() {
                if !c.is_whitespace() && c != '=' && c != '>' && c != '/' {
                    self.pos += c.len_utf8();
                } else {
                    break;
                }
            }
            if self.pos == attr_start {
                let step = self.src[self.pos..]
                    .chars()
                    .next()
                    .map(|c| c.len_utf8())
                    .unwrap_or(1);
                self.pos += step;
                continue;
            }
            let raw_key = self.src[attr_start..self.pos].to_ascii_lowercase();
            let clean_key: String = raw_key
                .chars()
                .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
                .collect();

            while let Some(c) = self.src[self.pos..].chars().next() {
                if c.is_whitespace() {
                    self.pos += c.len_utf8();
                } else {
                    break;
                }
            }

            let val = if self.src[self.pos..].starts_with('=') {
                self.pos += 1;
                while let Some(c) = self.src[self.pos..].chars().next() {
                    if c.is_whitespace() {
                        self.pos += c.len_utf8();
                    } else {
                        break;
                    }
                }
                if let Some(q) = self.src[self.pos..].chars().next() {
                    if q == '"' || q == '\'' {
                        self.pos += 1;
                        let v_start = self.pos;
                        if let Some(end_q) = self.src[self.pos..].find(q) {
                            let v = decode_html_entities(&self.src[v_start..v_start + end_q]);
                            self.pos += end_q + 1;
                            v
                        } else {
                            let v = decode_html_entities(&self.src[v_start..]);
                            self.pos = self.src.len();
                            v
                        }
                    } else {
                        let v_start = self.pos;
                        while let Some(c) = self.src[self.pos..].chars().next() {
                            if !c.is_whitespace() && c != '>' {
                                self.pos += c.len_utf8();
                            } else {
                                break;
                            }
                        }
                        decode_html_entities(&self.src[v_start..self.pos])
                    }
                } else {
                    String::new()
                }
            } else {
                "true".to_string()
            };

            if !clean_key.is_empty() {
                attrs.push((clean_key, val));
            }
        }

        Some((tag, attrs, self_closing))
    }
}

fn collect_plain_text(nodes: &[HtmlDomNode], preserve_ws: bool) -> String {
    let mut buf = String::new();
    for n in nodes {
        match n {
            HtmlDomNode::Text(t) => buf.push_str(t),
            HtmlDomNode::Element { tag, children, .. } => {
                if tag == "br" {
                    buf.push('\n');
                } else if !matches!(
                    tag.as_str(),
                    "script" | "style" | "svg" | "noscript" | "template"
                ) {
                    let sub = collect_plain_text(children, preserve_ws);
                    if !sub.is_empty() {
                        if !preserve_ws
                            && !buf.is_empty()
                            && !buf.ends_with(char::is_whitespace)
                            && matches!(tag.as_str(), "div" | "p" | "h1" | "h2" | "h3" | "h4" | "li")
                        {
                            buf.push(' ');
                        }
                        buf.push_str(&sub);
                    }
                }
            }
        }
    }
    if preserve_ws {
        buf.trim_matches('\n').to_string()
    } else {
        collapse_ws(&buf)
    }
}

fn map_html_tag_to_sml(tag: &str) -> &'static str {
    match tag {
        "h1" => "h1",
        "h2" => "h2",
        "h3" => "h3",
        "h4" => "h4",
        "h5" => "h5",
        "h6" => "h6",
        "p" => "p",
        "a" => "link",
        "img" | "picture" => "image",
        "figure" => "figure",
        "figcaption" => "figcaption",
        "hr" => "divider",
        "br" | "wbr" => "br",
        "ul" | "menu" => "ul",
        "ol" => "ol",
        "li" => "li",
        "dl" => "dl",
        "dt" => "dt",
        "dd" => "dd",
        "table" => "table",
        "caption" => "caption",
        "thead" => "thead",
        "tbody" => "tbody",
        "tfoot" => "tfoot",
        "tr" => "tr",
        "th" => "th",
        "td" => "td",
        "colgroup" => "colgroup",
        "col" => "col",
        "form" => "form",
        "fieldset" => "fieldset",
        "legend" => "legend",
        "label" => "label",
        "input" => "input",
        "textarea" => "textarea",
        "select" => "select",
        "optgroup" => "optgroup",
        "option" => "option",
        "datalist" => "datalist",
        "button" => "button",
        "output" => "output",
        "progress" => "progress",
        "meter" => "meter",
        "details" => "details",
        "summary" => "summary",
        "dialog" => "dialog",
        "header" => "header",
        "nav" => "navbar",
        "main" => "main",
        "section" => "section",
        "article" => "article",
        "aside" => "aside",
        "footer" => "footer",
        "address" => "address",
        "hgroup" => "hgroup",
        "search" => "search",
        "center" => "div",
        "blockquote" => "blockquote",
        "q" => "q",
        "pre" => "pre",
        "code" => "code",
        "kbd" => "kbd",
        "samp" => "samp",
        "var" => "var",
        "abbr" => "abbr",
        "cite" => "cite",
        "dfn" => "dfn",
        "mark" => "mark",
        "small" => "small",
        "strong" | "b" => "strong",
        "em" | "i" => "em",
        "u" | "ins" => "u",
        "s" | "del" | "strike" => "del",
        "sub" => "sub",
        "sup" => "sup",
        "time" => "time",
        "ruby" => "ruby",
        "rt" => "rt",
        "rp" => "rp",
        "bdi" => "bdi",
        "bdo" => "bdo",
        "span" | "font" | "data" => "span",
        "audio" => "audio",
        "video" => "video",
        "source" => "source",
        "track" => "track",
        "canvas" => "canvas",
        "svg" => "svg",
        "iframe" => "iframe",
        "embed" | "object" => "embed",
        "map" => "map",
        "area" => "area",
        "template" => "section",
        "noscript" => "noscript",
        _ => "div",
    }
}

fn extract_nav_links(
    nodes: &[HtmlDomNode],
    parent_active: bool,
    inside_li: bool,
    base: Option<&Url>,
    out: &mut Vec<(String, String, bool)>,
) {
    for node in nodes {
        if let HtmlDomNode::Element {
            tag,
            attrs,
            children,
        } = node
        {
            if is_non_rendered_html_element(tag, attrs) {
                continue;
            }
            // Never expand nested `<ul>`/`<ol>` dropdown submenus inside an `<li>` onto a static page!
            if inside_li && matches!(tag.as_str(), "ul" | "ol" | "menu") {
                continue;
            }
            let cls = attrs
                .iter()
                .find(|(k, _)| k == "class")
                .map(|(_, v)| v.to_ascii_lowercase())
                .unwrap_or_default();
            if inside_li
                && cls.split_whitespace().any(|c| {
                    c.contains("submenu")
                        || c.contains("sub-menu")
                        || c.contains("dropdown")
                        || c.contains("megamenu")
                        || c.contains("mega-menu")
                })
            {
                continue;
            }
            let aria_curr = attrs
                .iter()
                .find(|(k, _)| k == "aria-current")
                .map(|(_, v)| v == "page" || v == "true")
                .unwrap_or(false);
            let is_active = parent_active
                || aria_curr
                || cls
                    .split_whitespace()
                    .any(|c| c == "active" || c == "current" || c == "selected" || c == "w3-green");

            if tag == "a" || tag == "button" {
                let label = collect_plain_text(children, false);
                let href = attrs
                    .iter()
                    .find(|(k, _)| k == "href")
                    .map(|(_, v)| resolve_url_against_base(v, base))
                    .unwrap_or_default();
                if !label.is_empty() && label.chars().count() <= 40 {
                    out.push((label, href, is_active));
                }
            } else {
                extract_nav_links(
                    children,
                    is_active,
                    inside_li || tag == "li",
                    base,
                    out,
                );
            }
        }
    }
}

#[allow(dead_code)]
pub fn convert_html_to_sml(html: &str) -> String {
    convert_html_to_sml_with_base(html, None)
}

/// Converts any HTML document into SML with full W3Schools CSS3/CSS4 cascade support, CSS Grid &
/// Flexbox responsive layout mapping, Google `<script>` & `<noscript>` deferred image recovery,
/// and automatic temp-folder PNG image recoding!
/// Returns `Err` cleanly if the HTML exceeds safety limits or panics during translation.
pub fn try_convert_html_to_sml_with_base(html: &str, page_url: Option<&str>) -> Result<String, String> {
    if html.len() > MAX_HTML_INPUT_BYTES {
        let mb = html.len() as f64 / (1024.0 * 1024.0);
        let max_mb = MAX_HTML_INPUT_BYTES as f64 / (1024.0 * 1024.0);
        return Err(format!(
            "HTML page is too large to recode safely ({:.1} MB > {:.1} MB limit).",
            mb, max_mb
        ));
    }
    let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        convert_html_to_sml_inner(html, page_url)
    }));
    match res {
        Ok(Ok(sml)) => Ok(sml),
        Ok(Err(err)) => Err(err),
        Err(_) => Err("HTML translator encountered an unexpected error while recoding this page.".into()),
    }
}

pub fn convert_html_to_sml_with_base(html: &str, page_url: Option<&str>) -> String {
    match try_convert_html_to_sml_with_base(html, page_url) {
        Ok(sml) => sml,
        Err(err) => {
            let safe_err = err.replace('"', "'");
            format!(
                "space {{\n    title: \"HTML Translation Stopped\"\n    bg: #0f172a\n    fg: #f8fafc\n    container (padding: 24px, bg: #0f172a) {{\n        card (padding: 20px, bg: #1e293b, border_color: #ef4444, radius: 10px) {{\n            heading \"Unable to Recode HTML Page\" (size: 20px, color: #fca5a5)\n            text \"{}\" (color: #e2e8f0)\n        }}\n    }}\n}}\n",
                safe_err
            )
        }
    }
}

fn convert_html_to_sml_inner(html: &str, page_url: Option<&str>) -> Result<String, String> {
    let started_at = std::time::Instant::now();
    let mut tokenizer = HtmlTokenizer::new(html);
    let dom = tokenizer.parse_nodes(None);
    if started_at.elapsed().as_millis() > MAX_TRANSLATE_DURATION_MS {
        return Err("HTML page took too long to parse (> 3.5s) — skipped to keep SpaceBrowser responsive.".into());
    }

    let mut deferred_images: HashMap<String, String> = HashMap::new();
    extract_script_deferred_images(&dom, &mut deferred_images);

    let mut doc_title = "Converted Web Space".to_string();
    let mut doc_author = String::new();
    let mut meta_props: Vec<(String, String)> = Vec::new();
    let mut head_base_href: Option<String> = None;
    let mut external_css_hrefs: Vec<String> = Vec::new();
    let mut inline_style_blocks: Vec<String> = Vec::new();
    let mut state_vars: HashMap<String, String> = Vec::new().into_iter().collect();
    let mut body_inline_attrs: Vec<(String, String)> = Vec::new();
    let mut body_nodes: Vec<HtmlDomNode> = Vec::new();

    extract_document_parts(
        &dom,
        &mut doc_title,
        &mut doc_author,
        &mut meta_props,
        &mut head_base_href,
        &mut external_css_hrefs,
        &mut inline_style_blocks,
        &mut state_vars,
        &mut body_inline_attrs,
        &mut body_nodes,
    );

    if body_nodes.is_empty() {
        body_nodes = dom.clone();
    }

    let initial_base = page_url.and_then(|u| Url::parse(u).ok());
    let effective_base: Option<Url> = match (&head_base_href, &initial_base) {
        (Some(hb), Some(ib)) => ib
            .join(hb)
            .ok()
            .or_else(|| Url::parse(hb).ok())
            .or_else(|| Some(ib.clone())),
        (Some(hb), None) => Url::parse(hb).ok(),
        (None, Some(ib)) => Some(ib.clone()),
        (None, None) => None,
    };

    // Fetch up to 6 external `<link rel="stylesheet">` files in parallel + `<style>` blocks + `@import`s
    let mut css_sheet = CssStylesheet::default();
    for ext_css in fetch_stylesheets_parallel(&external_css_hrefs, effective_base.as_ref(), 6) {
        css_sheet.add_css(&ext_css);
        if started_at.elapsed().as_millis() > MAX_TRANSLATE_DURATION_MS {
            return Err("Stylesheets took too long to load (> 3.5s) — skipped to keep SpaceBrowser responsive.".into());
        }
    }

    collect_body_styles(&body_nodes, &mut inline_style_blocks);
    for block in &inline_style_blocks {
        css_sheet.add_css(block);
    }

    if !css_sheet.import_urls.is_empty() && started_at.elapsed().as_millis() <= MAX_TRANSLATE_DURATION_MS {
        let imports = std::mem::take(&mut css_sheet.import_urls);
        for imp_css in fetch_stylesheets_parallel(&imports, effective_base.as_ref(), 6) {
            css_sheet.add_css(&imp_css);
        }
    }

    // Resolve `html` & `body` CSS properties (upgrading `no-js` -> `js` on `<html>` to match desktop browser JS state)
    let html_root_classes: Vec<String> = dom
        .iter()
        .find_map(|n| match n {
            HtmlDomNode::Element { tag, attrs, .. } if tag == "html" => attrs
                .iter()
                .find(|(k, _)| k == "class")
                .map(|(_, v)| {
                    v.split_whitespace()
                        .map(|c| {
                            let cl = c.to_ascii_lowercase();
                            if cl == "no-js" { "js".to_string() } else { cl }
                        })
                        .collect()
                }),
            _ => None,
        })
        .unwrap_or_else(|| vec!["js".to_string()]);
    let html_info = ElementMatchInfo {
        tag: "html".into(),
        classes: html_root_classes,
        sibling_count: 1,
        ..Default::default()
    };
    let body_id = body_inline_attrs
        .iter()
        .find(|(k, _)| k == "id")
        .map(|(_, v)| v.clone());
    let body_classes: Vec<String> = body_inline_attrs
        .iter()
        .find(|(k, _)| k == "class")
        .map(|(_, v)| {
            v.split_whitespace()
                .map(|s| s.to_ascii_lowercase())
                .collect()
        })
        .unwrap_or_default();
    let body_style_str = body_inline_attrs
        .iter()
        .find(|(k, _)| k == "style")
        .map(|(_, v)| v.as_str());
    let body_info = ElementMatchInfo {
        tag: "body".into(),
        id: body_id,
        classes: body_classes,
        attrs: body_inline_attrs.clone(),
        child_index: 0,
        sibling_count: 1,
        prev_siblings: Vec::new(),
    };

    let mut body_css = css_sheet.compute_style(&html_info, &[], None);
    for (k, v) in css_sheet.compute_style(
        &body_info,
        std::slice::from_ref(&html_info),
        body_style_str,
    ) {
        body_css.insert(k, v);
    }
    if let Some((_, bgcolor)) = body_inline_attrs.iter().find(|(k, _)| k == "bgcolor") {
        body_css
            .entry("background-color".into())
            .or_insert_with(|| bgcolor.clone());
    }

    let detected_bg = body_css
        .get("background-color")
        .and_then(|v| extract_css_colors(v).0)
        .or_else(|| body_css.get("background").and_then(|v| extract_css_colors(v).0));

    let explicit_body_text = body_css
        .get("color")
        .and_then(|v| parse_css_color(v));

    let is_dark_site = match (detected_bg, explicit_body_text) {
        // If body explicitly declares dark ink (< 115 lum), the page's content surfaces are light paper
        // even if the outer backdrop (e.g. olive/teal/gray) has medium-dark luminance.
        (_, Some(tc)) if color_luminance(tc) < 115.0_f32 => false,
        (Some(bg), _) => color_luminance(bg) < 128.0_f32,
        (None, _) => false,
    };

    let bg_hex = detected_bg
        .map(color_to_hex)
        .unwrap_or_else(|| if is_dark_site { "#0c0f17".into() } else { "#ffffff".into() });

    let text_col = explicit_body_text.unwrap_or_else(|| {
        if is_dark_site {
            Color32::from_rgb(240, 244, 248)
        } else {
            Color32::from_rgb(28, 31, 36)
        }
    });

    let link_probe = ElementMatchInfo {
        tag: "a".into(),
        sibling_count: 1,
        ..Default::default()
    };
    let root_ancestors = vec![html_info, body_info];
    let link_css = css_sheet.compute_style(&link_probe, &root_ancestors, None);
    let accent_col = link_css
        .get("color")
        .and_then(|v| parse_css_color(v))
        .unwrap_or_else(|| {
            if is_dark_site {
                Color32::from_rgb(212, 175, 55)
            } else {
                Color32::from_rgb(26, 115, 232)
            }
        });

    let body_font = body_css
        .get("font-family")
        .or_else(|| body_css.get("font"))
        .map(|f| normalize_font_name(f).to_string())
        .unwrap_or_else(|| "system-ui".into());

    let h1_probe = ElementMatchInfo {
        tag: "h1".into(),
        sibling_count: 1,
        ..Default::default()
    };
    let h1_css = css_sheet.compute_style(&h1_probe, &root_ancestors, None);
    let heading_font = h1_css
        .get("font-family")
        .map(|f| normalize_font_name(f).to_string())
        .unwrap_or_else(|| body_font.clone());

    let body_align = body_css
        .get("text-align")
        .map(|ta| normalize_css_text_align(ta).to_string());

    let body_bg_image = ["background-image", "background"]
        .iter()
        .find_map(|prop| {
            body_css
                .get(*prop)
                .and_then(|v| extract_css_url(v))
                .and_then(|u| normalize_and_recode_image_src(&u, effective_base.as_ref()))
        });
    let body_bg_mode = compute_css_bg_mode(&body_css);
    let body_margin_zero = body_css
        .get("margin")
        .or_else(|| body_css.get("margin-top"))
        .and_then(|m| parse_css_px(m, 16.0_f32, 800.0_f32))
        .map(|px| px <= 1.0_f32)
        .unwrap_or(false);

    let mut out = String::new();
    out.push_str(&format!(
        "space \"{}\" (version: \"0.9.0\"{}) {{\n\n",
        escape_sml_string(&doc_title),
        if doc_author.is_empty() {
            String::new()
        } else {
            format!(", author: \"{}\"", escape_sml_string(&doc_author))
        }
    ));

    out.push_str("    @theme {\n");
    out.push_str(&format!(
        "        mode: {}\n",
        if is_dark_site { "dark" } else { "light" }
    ));
    out.push_str(&format!("        background: {}\n", bg_hex));
    if is_dark_site {
        out.push_str("        surface: rgba(22, 27, 38, 0.92)\n");
        out.push_str("        border: rgba(255, 255, 255, 0.14)\n");
        out.push_str("        text_muted: #94a3b8\n");
    } else {
        out.push_str("        surface: #ffffff\n");
        out.push_str("        border: rgba(25, 25, 25, 0.11)\n");
        out.push_str("        text_muted: #57606a\n");
    }
    out.push_str(&format!("        text_primary: {}\n", color_to_hex(text_col)));
    out.push_str(&format!("        accent: {}\n", color_to_hex(accent_col)));
    out.push_str(&format!("        link_color: {}\n", color_to_hex(accent_col)));
    if let Some(ref bimg) = body_bg_image {
        out.push_str(&format!("        bg_image: \"{}\"\n", escape_sml_string(bimg)));
        out.push_str(&format!("        bg_mode: \"{}\"\n", body_bg_mode));
    }
    if body_margin_zero {
        out.push_str("        page_margin: \"0px\"\n");
    }
    out.push_str(&format!("        font_heading: \"{}\"\n", heading_font));
    out.push_str(&format!("        font_body: \"{}\"\n", body_font));
    out.push_str("        font_mono: \"consolas\"\n");
    if let Some(bfs) = body_css
        .get("font-size")
        .and_then(|s| parse_css_px(s, 16.0_f32, 16.0_f32))
    {
        out.push_str(&format!(
            "        font_size: \"{:.1}\"\n",
            bfs.clamp(11.0_f32, 22.0_f32)
        ));
    }
    out.push_str("    }\n\n");

    out.push_str("    @meta {\n");
    out.push_str("        layout: \"web\"\n");
    if let Some(eb) = &effective_base {
        out.push_str(&format!(
            "        base: \"{}\"\n",
            escape_sml_string(eb.as_str())
        ));
    }
    for (k, v) in &meta_props {
        out.push_str(&format!("        {}: \"{}\"\n", k, escape_sml_string(v)));
    }
    out.push_str("    }\n\n");

    if !state_vars.is_empty() {
        out.push_str("    @state {\n");
        let mut keys: Vec<_> = state_vars.keys().cloned().collect();
        keys.sort();
        for k in keys {
            if let Some(v) = state_vars.get(&k) {
                out.push_str(&format!(
                    "        {}: \"{}\"\n",
                    k,
                    escape_sml_string(v)
                ));
            }
        }
        out.push_str("    }\n\n");
    }

    let body_stage_w = body_css
        .get("max-width")
        .or_else(|| body_css.get("width"))
        .and_then(|mw| parse_css_px(mw, 16.0_f32, 1180.0_f32))
        .filter(|w| *w >= 540.0_f32 && *w <= 1360.0_f32);

    // If <body> has no explicit fixed width, check its primary top-level wrapper element
    // (e.g. `.page-wrapper`, `#container`, `<main>`) so fixed-width 720–960px designs don't
    // default to an oversized `web_stage (max_width: "1120")`!
    let wrapper_stage_w = if body_stage_w.is_none() {
        body_nodes.iter().find_map(|ch| {
            if let HtmlDomNode::Element { tag, attrs, .. } = ch {
                if matches!(tag.as_str(), "div" | "main" | "section" | "article") {
                    let id = attrs
                        .iter()
                        .find(|(k, _)| k == "id")
                        .map(|(_, v)| v.clone());
                    let classes: Vec<String> = attrs
                        .iter()
                        .find(|(k, _)| k == "class")
                        .map(|(_, v)| v.split_whitespace().map(|s| s.to_ascii_lowercase()).collect())
                        .unwrap_or_default();
                    let inline_st = attrs
                        .iter()
                        .find(|(k, _)| k == "style")
                        .map(|(_, v)| v.as_str());
                    let info = ElementMatchInfo {
                        tag: tag.clone(),
                        id,
                        classes,
                        sibling_count: 1,
                        ..Default::default()
                    };
                    let cs = css_sheet.compute_style(&info, &root_ancestors, inline_st);
                    let w = cs
                        .get("max-width")
                        .or_else(|| cs.get("width"))
                        .and_then(|raw| {
                            if raw.trim().ends_with('%') {
                                None
                            } else {
                                parse_css_px(raw, 16.0_f32, 1180.0_f32)
                            }
                        });
                    if let Some(px) = w {
                        if (540.0_f32..=1280.0_f32).contains(&px) {
                            return Some(px);
                        }
                    }
                }
            }
            None
        })
    } else {
        None
    };

    let stage_max_w = body_stage_w
        .or(wrapper_stage_w)
        .map(|w| w.clamp(540.0_f32, 1360.0_f32))
        .unwrap_or(1120.0_f32);
    let mut stage_attrs = format!("max_width: \"{:.0}\"", stage_max_w);
    if let Some(al) = &body_align {
        stage_attrs.push_str(&format!(", align: \"{}\"", escape_sml_string(al)));
    }
    out.push_str(&format!("    web_stage ({}) {{\n", stage_attrs));

    let mut emitted_img_srcs = HashSet::new();
    let mut emit_ctx = EmitContext {
        base: effective_base.as_ref(),
        css_sheet: &css_sheet,
        deferred_images: &deferred_images,
        emitted_img_srcs: &mut emitted_img_srcs,
        is_dark_site,
        inherited_fg_stack: Vec::new(),
        inherited_bg_hint: None,
        emitted_nodes: 0,
        svg_recodes: 0,
        truncated: tokenizer.node_count >= MAX_DOM_NODES,
        timed_out: false,
        started_at,
    };

    // Hoist top-anchored `position: absolute/fixed` decorative picture divs (e.g., CSS Zen Garden `.extra1`..`.extra6`
    // placed at the bottom of `<body>` in HTML DOM order but pulled to `top: 0..299px` via CSS) to the top of the page!
    struct HoistedTopImg {
        top_px: f32,
        is_right: bool,
        src: String,
        w_px: Option<f32>,
        h_px: Option<f32>,
    }
    let mut top_abs_imgs: Vec<HoistedTopImg> = Vec::new();
    let mut remaining_body_nodes: Vec<HtmlDomNode> = Vec::with_capacity(body_nodes.len());
    let elem_total = body_nodes
        .iter()
        .filter(|n| matches!(n, HtmlDomNode::Element { .. }))
        .count();
    let mut elem_idx = 0usize;
    let mut prev_sigs = Vec::new();
    for node in &body_nodes {
        let mut hoisted = false;
        if let HtmlDomNode::Element {
            tag,
            attrs,
            children,
        } = node
        {
            let info = build_elem_match_info(tag, attrs, elem_idx, elem_total, &prev_sigs);
            prev_sigs.push(info.to_sig());
            elem_idx += 1;
            let is_empty_decor = matches!(tag.as_str(), "div" | "span")
                && children.iter().all(|c| match c {
                    HtmlDomNode::Text(t) => collapse_ws(t).is_empty(),
                    _ => false,
                });
            if is_empty_decor {
                let inline_st = attrs
                    .iter()
                    .find(|(k, _)| k == "style")
                    .map(|(_, v)| v.as_str());
                let ccss = css_sheet.compute_style(&info, &root_ancestors, inline_st);
                if is_css_visually_hidden(&ccss) {
                    hoisted = true;
                } else {
                    let is_abs = ccss
                        .get("position")
                        .map(|p| {
                            let pl = p.trim().to_ascii_lowercase();
                            pl == "absolute" || pl == "fixed"
                        })
                        .unwrap_or(false);
                    let bg_url_opt = ccss
                        .get("background-image")
                        .or_else(|| ccss.get("background"))
                        .and_then(|v| extract_css_url(v))
                        .and_then(|u| normalize_and_recode_image_src(&u, effective_base.as_ref()));
                    let top_px_opt = ccss
                        .get("top")
                        .and_then(|v| parse_css_px(v, 16.0_f32, 1000.0_f32));
                    let has_bottom = ccss.get("bottom").is_some();
                    if is_abs && !has_bottom {
                        if let (Some(src), Some(top_px)) = (bg_url_opt, top_px_opt) {
                            if (-20.0_f32..300.0_f32).contains(&top_px) {
                                let is_right = ccss.get("right").is_some()
                                    && ccss.get("left").is_none();
                                let w_px = ccss
                                    .get("width")
                                    .and_then(|v| parse_css_px(v, 16.0_f32, 1200.0_f32));
                                let h_px = ccss
                                    .get("height")
                                    .and_then(|v| parse_css_px(v, 16.0_f32, 960.0_f32));
                                top_abs_imgs.push(HoistedTopImg {
                                    top_px,
                                    is_right,
                                    src,
                                    w_px,
                                    h_px,
                                });
                                hoisted = true;
                            }
                        }
                    }
                }
            }
        }
        if !hoisted {
            remaining_body_nodes.push(node.clone());
        }
    }

    if !top_abs_imgs.is_empty() {
        top_abs_imgs.sort_by(|a, b| {
            a.top_px
                .partial_cmp(&b.top_px)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.is_right.cmp(&b.is_right))
        });
        let emit_hoisted_img = |out: &mut String, pad: &str, img: &HoistedTopImg, span: Option<usize>| {
            out.push_str(&format!("{}image (src: \"{}\"", pad, escape_sml_string(&img.src)));
            if let Some(w) = img.w_px {
                out.push_str(&format!(", width: \"{:.0}\"", w.clamp(24.0, 1200.0)));
            }
            if let Some(h) = img.h_px {
                out.push_str(&format!(", height: \"{:.0}\"", h.clamp(12.0, 960.0)));
            }
            if let Some(sp) = span {
                out.push_str(&format!(", span: \"{}\"", sp));
            }
            if img.is_right {
                out.push_str(", align: \"right\"");
            }
            out.push_str(")\n");
        };
        let mut ti = 0usize;
        while ti < top_abs_imgs.len() {
            // Pair left + right top-anchored hero artwork at the same vertical band (e.g. #021 `beauty.gif` + `graeser.gif`)
            if ti + 1 < top_abs_imgs.len()
                && (top_abs_imgs[ti + 1].top_px - top_abs_imgs[ti].top_px).abs() <= 40.0_f32
                && !top_abs_imgs[ti].is_right
                && top_abs_imgs[ti + 1].is_right
            {
                out.push_str("        grid (columns: \"12\", gap: \"8\") {\n");
                emit_hoisted_img(&mut out, "            ", &top_abs_imgs[ti], Some(8));
                emit_hoisted_img(&mut out, "            ", &top_abs_imgs[ti + 1], Some(4));
                out.push_str("        }\n");
                ti += 2;
            } else {
                emit_hoisted_img(&mut out, "        ", &top_abs_imgs[ti], None);
                ti += 1;
            }
        }
    }

    emit_sibling_slice(
        &remaining_body_nodes,
        2,
        &mut emit_ctx,
        &root_ancestors,
        body_align.as_deref(),
        None,
        &mut out,
    );

    if emit_ctx.timed_out {
        return Err("HTML page took too long to translate (> 3.5s) — skipped to keep SpaceBrowser responsive.".into());
    }

    if emit_ctx.truncated {
        out.push_str("        card (padding: 12px, bg: #1e293b, border_color: #f59e0b, radius: 8px) {\n");
        out.push_str("            text \"Notice: Large HTML page was safely truncated to keep SpaceBrowser responsive.\" (color: #fde68a, size: 13px)\n");
        out.push_str("        }\n");
    }

    out.push_str("    }\n");
    out.push_str("}\n");

    Ok(out)
}

struct EmitContext<'a> {
    base: Option<&'a Url>,
    css_sheet: &'a CssStylesheet,
    deferred_images: &'a HashMap<String, String>,
    emitted_img_srcs: &'a mut HashSet<String>,
    is_dark_site: bool,
    inherited_fg_stack: Vec<String>,
    inherited_bg_hint: Option<String>,
    emitted_nodes: usize,
    svg_recodes: usize,
    truncated: bool,
    timed_out: bool,
    started_at: std::time::Instant,
}

fn build_elem_match_info(
    tag: &str,
    attrs: &[(String, String)],
    child_index: usize,
    sibling_count: usize,
    prev_siblings: &[SimpleElementSig],
) -> ElementMatchInfo {
    let id = attrs
        .iter()
        .find(|(k, _)| k == "id")
        .map(|(_, v)| v.clone());
    let classes: Vec<String> = attrs
        .iter()
        .find(|(k, _)| k == "class")
        .map(|(_, v)| {
            v.split_whitespace()
                .map(|c| c.to_ascii_lowercase())
                .collect()
        })
        .unwrap_or_default();
    let tail_start = prev_siblings.len().saturating_sub(16);
    ElementMatchInfo {
        tag: tag.to_string(),
        id,
        classes,
        attrs: attrs.to_vec(),
        child_index,
        sibling_count,
        prev_siblings: prev_siblings[tail_start..].to_vec(),
    }
}

fn is_non_rendered_html_element(tag: &str, attrs: &[(String, String)]) -> bool {
    if matches!(
        tag,
        "script" | "style" | "head" | "meta" | "title" | "link" | "base" | "template" | "g-menu"
    ) {
        return true;
    }
    if tag == "iframe" {
        let is_callout_or_pres = attrs.iter().any(|(k, v)| {
            (k == "role" && v.eq_ignore_ascii_case("presentation"))
                || (k == "name" && v.eq_ignore_ascii_case("callout"))
        });
        if is_callout_or_pres {
            return true;
        }
    }
    if tag == "dialog" {
        let is_open = attrs
            .iter()
            .find(|(k, _)| k == "open")
            .map(|(_, v)| !v.eq_ignore_ascii_case("false"))
            .unwrap_or(false);
        if !is_open {
            return true;
        }
    }
    has_html_hidden_attr_for_tag(tag, attrs)
}

fn is_rendered_element_candidate(node: &HtmlDomNode) -> bool {
    match node {
        HtmlDomNode::Element { tag, attrs, .. } => !is_non_rendered_html_element(tag, attrs),
        HtmlDomNode::Text(_) => false,
    }
}

fn svg_raw_has_drawable_shapes(raw_svg: &str) -> bool {
    let lower = raw_svg.to_ascii_lowercase();
    lower.contains("<path")
        || lower.contains("<circle")
        || lower.contains("<rect")
        || lower.contains("<polygon")
        || lower.contains("<polyline")
        || lower.contains("<line")
        || lower.contains("<ellipse")
}

/// Returns `true` only when `node` produces actual visible UI (text, media, form controls, links,
/// tables, dividers, or CSS background image). Empty SPA/JS placeholder `<div>`/`<span>` mount
/// points return `false` so they never split flex/grid layouts into phantom columns!
fn is_non_empty_visual_element(
    node: &HtmlDomNode,
    base: Option<&Url>,
    deferred: &HashMap<String, String>,
) -> bool {
    match node {
        HtmlDomNode::Text(t) => !collapse_ws(t).is_empty(),
        HtmlDomNode::Element {
            tag,
            attrs,
            children,
        } => {
            if is_non_rendered_html_element(tag, attrs) {
                return false;
            }
            if tag == "input" {
                let is_hidden_or_file = attrs.iter().any(|(k, v)| {
                    k == "type"
                        && (v.eq_ignore_ascii_case("hidden") || v.eq_ignore_ascii_case("file"))
                });
                return !is_hidden_or_file;
            }
            if matches!(
                tag.as_str(),
                "textarea" | "select" | "hr" | "br" | "table" | "iframe" | "video" | "audio"
            ) {
                return true;
            }
            if tag == "img" || tag == "picture" {
                return extract_best_image_src(attrs, children, base, deferred).is_some();
            }
            if tag == "svg" {
                let raw = children
                    .iter()
                    .filter_map(|c| match c {
                        HtmlDomNode::Text(t) => Some(t.as_str()),
                        _ => None,
                    })
                    .collect::<Vec<_>>()
                    .join("");
                return svg_raw_has_drawable_shapes(&raw);
            }
            if tag == "noscript" {
                return children
                    .iter()
                    .any(|c| node_contains_image_descendant(c, base, deferred));
            }
            if let Some((_, st)) = attrs.iter().find(|(k, _)| k == "style") {
                if st.to_ascii_lowercase().contains("url(") {
                    return true;
                }
            }
            if tag == "a" || tag == "button" {
                let has_lbl = !collect_plain_text(children, false).is_empty()
                    || attrs.iter().any(|(k, v)| {
                        matches!(k.as_str(), "aria-label" | "title" | "value") && !v.trim().is_empty()
                    });
                if has_lbl {
                    return true;
                }
            }
            children
                .iter()
                .any(|c| is_non_empty_visual_element(c, base, deferred))
        }
    }
}

fn node_contains_image_descendant(
    node: &HtmlDomNode,
    base: Option<&Url>,
    deferred: &HashMap<String, String>,
) -> bool {
    match node {
        HtmlDomNode::Element {
            tag,
            attrs,
            children,
        } => {
            if tag == "img" || tag == "picture" {
                return extract_best_image_src(attrs, children, base, deferred).is_some();
            }
            if let Some((_, st)) = attrs.iter().find(|(k, _)| k == "style") {
                if st.to_ascii_lowercase().contains("url(") {
                    return true;
                }
            }
            children
                .iter()
                .any(|c| node_contains_image_descendant(c, base, deferred))
        }
        HtmlDomNode::Text(_) => false,
    }
}

fn emit_sibling_slice(
    nodes: &[HtmlDomNode],
    indent: usize,
    ctx: &mut EmitContext<'_>,
    ancestors: &[ElementMatchInfo],
    inherited_align: Option<&str>,
    grid_track_spans: Option<&[usize]>,
    out: &mut String,
) {
    let elem_total = nodes
        .iter()
        .filter(|n| is_rendered_element_candidate(n))
        .count();
    let mut prev_sigs: Vec<SimpleElementSig> = Vec::with_capacity(elem_total);
    let mut elem_idx = 0usize;
    let mut track_idx = 0usize;

    for node in nodes {
        match node {
            HtmlDomNode::Text(_) => {
                let dummy = ElementMatchInfo::default();
                emit_sml_node(
                    node,
                    &dummy,
                    indent,
                    ctx,
                    ancestors,
                    inherited_align,
                    None,
                    out,
                );
            }
            HtmlDomNode::Element { tag, attrs, .. } => {
                if !is_rendered_element_candidate(node) {
                    continue;
                }
                let info = build_elem_match_info(tag, attrs, elem_idx, elem_total, &prev_sigs);
                let is_visual = is_non_empty_visual_element(node, ctx.base, ctx.deferred_images);
                if grid_track_spans.is_some() && !is_visual && tag != "input" {
                    prev_sigs.push(info.to_sig());
                    elem_idx += 1;
                    continue;
                }
                let forced_span = if is_visual {
                    let sp = grid_track_spans.map(|tracks| {
                        if tracks.is_empty() {
                            4
                        } else {
                            tracks[track_idx % tracks.len()]
                        }
                    });
                    track_idx += 1;
                    sp
                } else {
                    None
                };
                emit_sml_node(
                    node,
                    &info,
                    indent,
                    ctx,
                    ancestors,
                    inherited_align,
                    forced_span,
                    out,
                );
                prev_sigs.push(info.to_sig());
                elem_idx += 1;
            }
        }
    }
}

fn collect_body_styles(nodes: &[HtmlDomNode], blocks: &mut Vec<String>) {
    for n in nodes {
        if let HtmlDomNode::Element { tag, children, .. } = n {
            if tag == "style" {
                for ch in children {
                    if let HtmlDomNode::Text(css) = ch {
                        blocks.push(css.clone());
                    }
                }
            } else if tag != "script" {
                collect_body_styles(children, blocks);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn extract_document_parts(
    nodes: &[HtmlDomNode],
    doc_title: &mut String,
    doc_author: &mut String,
    meta_props: &mut Vec<(String, String)>,
    base_href: &mut Option<String>,
    external_css_hrefs: &mut Vec<String>,
    inline_style_blocks: &mut Vec<String>,
    state_vars: &mut HashMap<String, String>,
    body_inline_attrs: &mut Vec<(String, String)>,
    body_nodes: &mut Vec<HtmlDomNode>,
) {
    for node in nodes {
        if let HtmlDomNode::Element {
            tag,
            attrs,
            children,
        } = node
        {
            match tag.as_str() {
                "html" => {
                    extract_document_parts(
                        children,
                        doc_title,
                        doc_author,
                        meta_props,
                        base_href,
                        external_css_hrefs,
                        inline_style_blocks,
                        state_vars,
                        body_inline_attrs,
                        body_nodes,
                    );
                }
                "head" => {
                    for hc in children {
                        if let HtmlDomNode::Element {
                            tag: htag,
                            attrs: hattrs,
                            children: hchildren,
                        } = hc
                        {
                            if htag == "title" {
                                let t = collect_plain_text(hchildren, false);
                                if !t.is_empty() {
                                    *doc_title = t;
                                }
                            } else if htag == "meta" {
                                let name = hattrs
                                    .iter()
                                    .find(|(k, _)| k == "name" || k == "property")
                                    .map(|(_, v)| v.clone());
                                let content = hattrs
                                    .iter()
                                    .find(|(k, _)| k == "content")
                                    .map(|(_, v)| v.clone());
                                if let (Some(n), Some(c)) = (name, content) {
                                    let safe_n: String = n
                                        .chars()
                                        .map(|ch| {
                                            if ch.is_ascii_alphanumeric() {
                                                ch.to_ascii_lowercase()
                                            } else {
                                                '_'
                                            }
                                        })
                                        .collect();
                                    if safe_n == "author" {
                                        *doc_author = c.clone();
                                    }
                                    if !safe_n.is_empty() {
                                        meta_props.push((safe_n, c));
                                    }
                                }
                            } else if htag == "base" {
                                if let Some((_, href)) = hattrs.iter().find(|(k, _)| k == "href") {
                                    *base_href = Some(href.clone());
                                }
                            } else if htag == "link" {
                                let rel_val = hattrs
                                    .iter()
                                    .find(|(k, _)| k == "rel")
                                    .map(|(_, v)| v.to_ascii_lowercase())
                                    .unwrap_or_default();
                                let as_style = hattrs
                                    .iter()
                                    .find(|(k, _)| k == "as")
                                    .map(|(_, v)| v.eq_ignore_ascii_case("style"))
                                    .unwrap_or(false);
                                if rel_val.contains("stylesheet")
                                    || (rel_val.contains("preload") && as_style)
                                {
                                    if let Some((_, href)) = hattrs.iter().find(|(k, _)| k == "href")
                                    {
                                        external_css_hrefs.push(href.clone());
                                    }
                                }
                            } else if htag == "style" {
                                for sc in hchildren {
                                    if let HtmlDomNode::Text(css) = sc {
                                        inline_style_blocks.push(css.clone());
                                    }
                                }
                            }
                        }
                    }
                }
                "body" => {
                    *body_inline_attrs = attrs.clone();
                    collect_form_states(children, state_vars);
                    body_nodes.extend_from_slice(children);
                }
                _ => {
                    collect_form_states(std::slice::from_ref(node), state_vars);
                }
            }
        }
    }
}

fn collect_form_states(nodes: &[HtmlDomNode], state_vars: &mut HashMap<String, String>) {
    for node in nodes {
        if let HtmlDomNode::Element {
            tag,
            attrs,
            children,
        } = node
        {
            if is_non_rendered_html_element(tag, attrs) {
                continue;
            }
            if matches!(tag.as_str(), "input" | "textarea" | "select") {
                let is_non_state_btn = tag == "input"
                    && attrs.iter().any(|(k, v)| {
                        k == "type"
                            && matches!(
                                v.to_ascii_lowercase().as_str(),
                                "submit" | "reset" | "button" | "image" | "file"
                            )
                    });
                if !is_non_state_btn {
                    let key_attr = attrs
                        .iter()
                        .find(|(k, _)| k == "name")
                        .or_else(|| attrs.iter().find(|(k, _)| k == "id"));
                    if let Some((_, name)) = key_attr {
                        let safe_key: String = name
                            .chars()
                            .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
                            .collect();
                        if !safe_key.is_empty() {
                            let default_val = attrs
                                .iter()
                                .find(|(k, _)| k == "value")
                                .map(|(_, v)| v.clone())
                                .unwrap_or_else(|| collect_plain_text(children, false));
                            state_vars.entry(safe_key).or_insert(default_val);
                        }
                    }
                }
            }
            collect_form_states(children, state_vars);
        }
    }
}

fn has_html_hidden_attr_for_tag(tag: &str, attrs: &[(String, String)]) -> bool {
    let mut role_val: Option<&str> = None;
    let mut has_href_or_media = false;
    let mut class_val: &str = "";
    let mut id_val: &str = "";

    for (k, v) in attrs {
        match k.as_str() {
            "hidden" if !v.eq_ignore_ascii_case("false") => return true,
            "popover" => return true,
            "aria-hidden" if v.eq_ignore_ascii_case("true") && tag != "svg" => {
                return true;
            }
            "id" => {
                id_val = v.trim();
            }
            "role" => {
                role_val = Some(v.trim());
            }
            "class" => {
                class_val = v.as_str();
            }
            "href" | "src" | "data-src" | "onclick" | "data-url" => {
                if !v.trim().is_empty() {
                    has_href_or_media = true;
                }
            }
            "style" => {
                let sl = v.to_ascii_lowercase().replace(' ', "");
                if sl.contains("display:none")
                    || sl.contains("visibility:hidden")
                    || sl.contains("opacity:0;")
                    || sl.ends_with("opacity:0")
                {
                    return true;
                }
            }
            _ => {}
        }
    }

    if !id_val.is_empty() {
        let idl = id_val.to_ascii_lowercase();
        if matches!(
            idl.as_str(),
            "skiptocontent"
                | "skip-to-content"
                | "skip-link"
                | "skiplink"
                | "skip-nav"
                | "skipnav"
        ) {
            return true;
        }
    }

    if let Some(role) = role_val {
        let rl = role.to_ascii_lowercase();
        if matches!(
            rl.as_str(),
            "menu"
                | "menubar"
                | "listbox"
                | "menuitem"
                | "menuitemcheckbox"
                | "menuitemradio"
                | "option"
                | "tooltip"
        ) && tag != "option"
        {
            return true;
        }
        // Skip autocomplete suggestion row templates (`<li class="sbct" role="presentation">`)
        if rl == "presentation"
            && tag == "li"
            && class_val
                .split_whitespace()
                .any(|c| c.eq_ignore_ascii_case("sbct"))
        {
            return true;
        }
        // Skip JS-only `<div role="button">` / `<span role="button">` controls with no `href`
        if rl == "button" && matches!(tag, "div" | "span") && !has_href_or_media {
            return true;
        }
    }

    let tokens: Vec<String> = class_val
        .split_whitespace()
        .map(|c| c.to_ascii_lowercase())
        .collect();
    let is_explicitly_open = tokens
        .iter()
        .any(|c| matches!(c.as_str(), "open" | "is-open" | "show" | "active" | "expanded"));

    for c in &tokens {
        // Screen-reader-only / skip-link / mobile-only / no-js fallback classes
        if matches!(
            c.as_str(),
            "uubt9"
                | "aajzcb"
                | "visuallyhidden"
                | "visually-hidden"
                | "u-visually-hidden"
                | "sr-only"
                | "u-sr-only"
                | "screen-reader-text"
                | "screen-reader-only"
                | "assistive-text"
                | "offscreen"
                | "show-for-sr"
                | "skip-link"
                | "skip-to-content"
                | "skip-main"
                | "show-on-focus"
                | "no-js-only"
                | "charm-menu--no-js"
                | "charm-students--no-js"
                | "dropdown-nav"
                | "mobile-top-nav"
                | "mobile-only"
                | "visible-xs"
                | "d-md-none"
                | "d-lg-none"
                | "md:hidden"
                | "lg:hidden"
        ) || c.ends_with("--no-js")
        {
            return true;
        }
        // Collapsed dropdown / mega-menu containers
        if !is_explicitly_open
            && matches!(tag, "ul" | "div")
            && matches!(
                c.as_str(),
                "sub-menu"
                    | "submenu"
                    | "dropdown-menu"
                    | "megamenu"
                    | "mega-menu"
                    | "nav-dropdown"
            )
        {
            return true;
        }
    }

    // Mobile duplicate nav lists (e.g. `<ul class="top-upper-nav mobile">`)
    if matches!(tag, "ul" | "nav" | "div")
        && tokens.iter().any(|c| c == "mobile")
        && !tokens.iter().any(|c| c == "desktop")
    {
        return true;
    }

    false
}

fn is_css_visually_hidden(css: &HashMap<String, String>) -> bool {
    if css
        .get("display")
        .map(|d| d.trim().eq_ignore_ascii_case("none"))
        .unwrap_or(false)
        || css
            .get("visibility")
            .map(|v| {
                let vt = v.trim();
                vt.eq_ignore_ascii_case("hidden") || vt.eq_ignore_ascii_case("collapse")
            })
            .unwrap_or(false)
        || css
            .get("opacity")
            .and_then(|o| o.trim().parse::<f32>().ok())
            .map(|op| op <= 0.01_f32)
            .unwrap_or(false)
    {
        return true;
    }

    // Screen-reader CSS clipping (`clip: rect(0 0 0 0)` / `clip-path: inset(50%)`)
    if let Some(clip) = css.get("clip") {
        let cl = clip.to_ascii_lowercase().replace(' ', "");
        if cl.starts_with("rect(0") || cl == "rect(1px,1px,1px,1px)" {
            return true;
        }
    }
    if let Some(cp) = css.get("clip-path") {
        let cpl = cp.to_ascii_lowercase().replace(' ', "");
        if cpl.starts_with("inset(50%") || cpl.starts_with("inset(100%") {
            return true;
        }
    }

    // Off-screen positioning (`position: absolute|fixed; left: -9999px`)
    let pos_abs = css
        .get("position")
        .map(|p| {
            let pl = p.trim().to_ascii_lowercase();
            pl == "absolute" || pl == "fixed"
        })
        .unwrap_or(false);
    if pos_abs {
        for side in ["left", "top"] {
            if let Some(px) = css
                .get(side)
                .and_then(|v| parse_css_px(v, 16.0_f32, 1000.0_f32))
            {
                if px <= -500.0_f32 {
                    return true;
                }
            }
        }
        // `width: 1px; height: 1px; overflow: hidden` visually-hidden pattern
        let w_tiny = css
            .get("width")
            .and_then(|v| parse_css_px(v, 16.0_f32, 1000.0_f32))
            .map(|w| w <= 2.0_f32)
            .unwrap_or(false);
        let h_tiny = css
            .get("height")
            .and_then(|v| parse_css_px(v, 16.0_f32, 1000.0_f32))
            .map(|h| h <= 2.0_f32)
            .unwrap_or(false);
        let ov_hidden = css
            .get("overflow")
            .map(|o| o.to_ascii_lowercase().contains("hidden"))
            .unwrap_or(false);
        if w_tiny && h_tiny && ov_hidden {
            return true;
        }
    }

    false
}

fn is_tiny_decorative_icon_img(node: &HtmlDomNode) -> bool {
    let HtmlDomNode::Element { tag, attrs, .. } = node else {
        return false;
    };
    if tag != "img" {
        return false;
    }
    let alt_empty = attrs
        .iter()
        .find(|(k, _)| k == "alt")
        .map(|(_, v)| v.trim().is_empty())
        .unwrap_or(true);
    let small_dim = attrs
        .iter()
        .find(|(k, _)| k == "width" || k == "height")
        .and_then(|(_, v)| parse_explicit_non_pct_px(v))
        .map(|px| px <= 24.0_f32)
        .unwrap_or(false)
        || extract_inline_style_px(attrs, "height")
            .or_else(|| extract_inline_style_px(attrs, "width"))
            .map(|px| px <= 24.0_f32)
            .unwrap_or(false);
    alt_empty && small_dim
}

fn node_has_real_img_tag_descendant(
    nodes: &[HtmlDomNode],
    base: Option<&Url>,
    deferred: &HashMap<String, String>,
) -> bool {
    nodes.iter().any(|n| match n {
        HtmlDomNode::Element {
            tag,
            attrs,
            children,
        } => {
            if is_non_rendered_html_element(tag, attrs) {
                false
            } else if tag == "img" || tag == "picture" {
                extract_best_image_src(attrs, children, base, deferred).is_some()
            } else {
                node_has_real_img_tag_descendant(children, base, deferred)
            }
        }
        HtmlDomNode::Text(_) => false,
    })
}

fn is_skip_to_content_anchor(
    tag: &str,
    attrs: &[(String, String)],
    children: &[HtmlDomNode],
) -> bool {
    if tag != "a" {
        return false;
    }
    let is_hash_href = attrs
        .iter()
        .find(|(k, _)| k == "href")
        .map(|(_, v)| v.trim().starts_with('#'))
        .unwrap_or(false);
    if !is_hash_href {
        return false;
    }
    let txt = collect_plain_text(children, false).to_ascii_lowercase();
    txt.starts_with("skip to ") || txt == "skip navigation" || txt == "skip nav"
}

fn contains_only_inline_text_or_tiny_icon(nodes: &[HtmlDomNode]) -> bool {
    nodes.iter().all(|n| match n {
        HtmlDomNode::Text(_) => true,
        HtmlDomNode::Element {
            tag,
            attrs,
            children,
        } => {
            let has_logo_or_bg = attrs.iter().any(|(k, v)| {
                (k == "class" && v.to_ascii_lowercase().contains("logo"))
                    || (k == "style" && v.to_ascii_lowercase().contains("url("))
            });
            if has_logo_or_bg {
                return false;
            }
            is_tiny_decorative_icon_img(n)
                || (matches!(
                    tag.as_str(),
                    "span"
                        | "strong"
                        | "b"
                        | "em"
                        | "i"
                        | "u"
                        | "small"
                        | "font"
                        | "sub"
                        | "sup"
                        | "mark"
                        | "abbr"
                        | "time"
                        | "bdi"
                        | "bdo"
                ) && contains_only_inline_text_or_tiny_icon(children))
        }
    })
}

#[derive(Clone)]
enum HorizontalBarItem<'a> {
    Node(&'a HtmlDomNode, Vec<ElementMatchInfo>),
    Spacer,
}

fn child_pushes_bar_right(
    tag: &str,
    attrs: &[(String, String)],
    css: &HashMap<String, String>,
) -> bool {
    let id_is_gb = attrs
        .iter()
        .any(|(k, v)| k == "id" && v.eq_ignore_ascii_case("gb"));
    let class_pushes = attrs
        .iter()
        .find(|(k, _)| k == "class")
        .map(|(_, v)| {
            v.split_whitespace()
                .any(|c| c == "LX3sZb" || c == "gb_Pa" || c == "ms-auto" || c == "ml-auto")
        })
        .unwrap_or(false);
    let flex_grow = css
        .get("flex-grow")
        .and_then(|fg| fg.trim().parse::<f32>().ok())
        .map(|g| g >= 0.5_f32)
        .unwrap_or(false)
        || css
            .get("flex")
            .and_then(|f| f.split_whitespace().next())
            .and_then(|tok| tok.parse::<f32>().ok())
            .map(|g| g >= 0.5_f32)
            .unwrap_or(false);
    let ml_auto = css
        .get("margin-left")
        .map(|m| m.trim().eq_ignore_ascii_case("auto"))
        .unwrap_or(false);
    let float_right = css
        .get("float")
        .map(|f| f.trim().eq_ignore_ascii_case("right"))
        .unwrap_or(false);
    let jc_end = css
        .get("justify-content")
        .map(|j| {
            let jl = j.to_ascii_lowercase();
            jl.contains("end") || jl.contains("right")
        })
        .unwrap_or(false);
    tag != "a"
        && tag != "button"
        && tag != "input"
        && (id_is_gb || class_pushes || flex_grow || ml_auto || float_right || jc_end)
}

fn collect_horizontal_bar_items<'a>(
    nodes: &'a [HtmlDomNode],
    ancestors: &[ElementMatchInfo],
    parent_space_between: bool,
    ctx: &EmitContext<'_>,
    inner_align: &mut Option<String>,
    out: &mut Vec<HorizontalBarItem<'a>>,
) -> bool {
    let elem_total = nodes
        .iter()
        .filter(|n| is_rendered_element_candidate(n))
        .count();
    let mut elem_idx = 0usize;
    let mut prev_sigs: Vec<SimpleElementSig> = Vec::new();

    for n in nodes {
        match n {
            HtmlDomNode::Text(t) => {
                let c = collapse_ws(t);
                if c.is_empty() || matches!(c.as_str(), "|" | "•" | "·" | "-" | "–" | "—") {
                    continue;
                }
                return false;
            }
            HtmlDomNode::Element {
                tag,
                attrs,
                children,
            } => {
                if matches!(tag.as_str(), "noscript" | "br" | "wbr")
                    || is_non_rendered_html_element(tag, attrs)
                    || is_skip_to_content_anchor(tag, attrs, children)
                {
                    continue;
                }
                let info = build_elem_match_info(tag, attrs, elem_idx, elem_total, &prev_sigs);
                prev_sigs.push(info.to_sig());
                elem_idx += 1;

                let inline_st = attrs
                    .iter()
                    .find(|(k, _)| k == "style")
                    .map(|(_, v)| v.as_str());
                let ccss = ctx.css_sheet.compute_style(&info, ancestors, inline_st);
                if is_css_visually_hidden(&ccss) {
                    continue;
                }
                if !is_non_empty_visual_element(n, ctx.base, ctx.deferred_images) {
                    continue;
                }

                if tag == "a" || tag == "button" {
                    let in_header_bar = ancestors.iter().any(|a| a.tag == "header");
                    let has_large_img = children.iter().any(|c| match c {
                        HtmlDomNode::Element {
                            tag: ct,
                            attrs: cattrs,
                            ..
                        } if ct == "img" || ct == "picture" => {
                            if is_tiny_decorative_icon_img(c) {
                                false
                            } else if in_header_bar && out.is_empty() {
                                // Allow compact brand logo image as first item of a `<header>` bar!
                                let too_wide = cattrs
                                    .iter()
                                    .find(|(k, _)| k == "width")
                                    .and_then(|(_, v)| parse_explicit_non_pct_px(v))
                                    .map(|px| px > 260.0_f32)
                                    .unwrap_or(false);
                                let too_tall = cattrs
                                    .iter()
                                    .find(|(k, _)| k == "height")
                                    .and_then(|(_, v)| parse_explicit_non_pct_px(v))
                                    .map(|px| px > 90.0_f32)
                                    .unwrap_or(false);
                                too_wide || too_tall
                            } else {
                                true
                            }
                        }
                        _ => false,
                    });
                    if has_large_img {
                        return false;
                    }
                    let txt = collect_plain_text(children, false);
                    if txt.chars().count() > 80 {
                        return false;
                    }
                    let has_svg = children.iter().any(|c| {
                        matches!(c, HtmlDomNode::Element { tag: ct, .. } if ct == "svg")
                    });
                    if tag == "button" && txt.is_empty() && !has_svg {
                        continue;
                    }
                    out.push(HorizontalBarItem::Node(n, ancestors.to_vec()));
                } else if tag == "input" {
                    let itype = attrs
                        .iter()
                        .find(|(k, _)| k == "type")
                        .map(|(_, v)| v.trim().to_ascii_lowercase())
                        .unwrap_or_else(|| "text".into());
                    if itype == "hidden" {
                        continue;
                    }
                    if matches!(itype.as_str(), "submit" | "button" | "reset") {
                        out.push(HorizontalBarItem::Node(n, ancestors.to_vec()));
                    } else {
                        return false;
                    }
                } else if matches!(
                    tag.as_str(),
                    "div" | "span" | "ul" | "li" | "center" | "g-popup"
                ) || (tag == "nav"
                    && (parent_space_between
                        || (!out.is_empty() && ancestors.iter().any(|a| a.tag == "header"))))
                    || tag.contains('-')
                {
                    if inner_align.is_none() {
                        if tag == "center" {
                            *inner_align = Some("center".to_string());
                        } else if let Some((_, av)) = attrs.iter().find(|(k, _)| k == "align") {
                            let al = av.trim().to_ascii_lowercase();
                            if matches!(al.as_str(), "center" | "right" | "left") {
                                *inner_align = Some(al);
                            }
                        } else if let Some(jc) = ccss.get("justify-content") {
                            let jl = jc.to_ascii_lowercase();
                            if jl.contains("center") {
                                *inner_align = Some("center".to_string());
                            } else if jl.contains("end") || jl.contains("right") {
                                *inner_align = Some("right".to_string());
                            }
                        } else if let Some(ta) = ccss.get("text-align") {
                            let mapped = normalize_css_text_align(ta);
                            if matches!(mapped, "center" | "right") {
                                *inner_align = Some(mapped.to_string());
                            }
                        } else if ccss.get("margin-left").map(|s| s.trim()) == Some("auto")
                            && ccss.get("margin-right").map(|s| s.trim()) == Some("auto")
                        {
                            *inner_align = Some("center".to_string());
                        }
                    }
                    let is_structural_group = matches!(tag.as_str(), "div" | "ul" | "nav");
                    let pushes_right = child_pushes_bar_right(tag, attrs, &ccss)
                        || (tag == "nav"
                            && !out.is_empty()
                            && ancestors.iter().any(|a| a.tag == "header")
                            && !out.iter().any(|it| matches!(it, HorizontalBarItem::Spacer)));
                    let need_sep_before = ((parent_space_between && is_structural_group)
                        || pushes_right)
                        && out
                            .last()
                            .map(|item| matches!(item, HorizontalBarItem::Node(_, _)))
                            .unwrap_or(false);
                    let len_before = out.len();
                    if need_sep_before {
                        out.push(HorizontalBarItem::Spacer);
                    }
                    let child_sb = ccss
                        .get("justify-content")
                        .map(|j| j.to_ascii_lowercase().contains("between"))
                        .unwrap_or(false);
                    let mut next_anc = ancestors.to_vec();
                    next_anc.push(info);
                    if !collect_horizontal_bar_items(
                        children,
                        &next_anc,
                        child_sb,
                        ctx,
                        inner_align,
                        out,
                    ) {
                        return false;
                    }
                    // Remove tentative spacer if this wrapper produced no nodes
                    if need_sep_before && out.len() == len_before + 1 {
                        out.pop();
                    }
                } else if tag == "svg" {
                    let raw = children
                        .iter()
                        .filter_map(|c| match c {
                            HtmlDomNode::Text(t) => Some(t.as_str()),
                            _ => None,
                        })
                        .collect::<Vec<_>>()
                        .join("");
                    if svg_raw_has_drawable_shapes(&raw) {
                        out.push(HorizontalBarItem::Node(n, ancestors.to_vec()));
                    }
                } else {
                    return false;
                }
            }
        }
    }
    true
}

fn extract_svg_title(raw_svg: &str) -> Option<String> {
    let start = find_ascii_case_insensitive(raw_svg, "<title>")? + 7;
    let end = start + find_ascii_case_insensitive(&raw_svg[start..], "</title>")?;
    let t = collapse_ws(&decode_html_entities(&raw_svg[start..end]));
    if t.is_empty() {
        None
    } else {
        Some(t)
    }
}

fn parse_svg_viewbox_full(attrs: &[(String, String)]) -> Option<(f32, f32, f32, f32)> {
    let vb = attrs
        .iter()
        .find(|(k, _)| k == "viewbox")
        .map(|(_, v)| v.as_str())?;
    let nums: Vec<f32> = vb
        .split(|c: char| c.is_whitespace() || c == ',')
        .filter(|s| !s.is_empty())
        .filter_map(|s| s.parse::<f32>().ok())
        .collect();
    if nums.len() == 4 {
        Some((nums[0], nums[1], nums[2], nums[3]))
    } else {
        None
    }
}

fn parse_explicit_non_pct_px(val: &str) -> Option<f32> {
    let t = val.trim();
    if t.is_empty() || t.ends_with('%') || t.eq_ignore_ascii_case("auto") {
        return None;
    }
    parse_css_px(t, 16.0_f32, 0.0_f32)
}

fn extract_inline_style_px(attrs: &[(String, String)], prop: &str) -> Option<f32> {
    let style = attrs
        .iter()
        .find(|(k, _)| k == "style")
        .map(|(_, v)| v.as_str())?;
    for decl in style.split(';') {
        if let Some((k, v)) = decl.split_once(':') {
            if k.trim().eq_ignore_ascii_case(prop) {
                if let Some(px) = parse_explicit_non_pct_px(v) {
                    if px > 0.0_f32 {
                        return Some(px);
                    }
                }
            }
        }
    }
    None
}

fn is_search_form_element(tag: &str, attrs: &[(String, String)]) -> bool {
    if tag != "form" {
        return false;
    }
    attrs.iter().any(|(k, v)| {
        (k == "role" && v.eq_ignore_ascii_case("search"))
            || (k == "action" && {
                let al = v.to_ascii_lowercase();
                al == "/search" || al.ends_with("/search") || al.contains("/search?")
            })
    })
}

fn normalize_css_text_align(raw: &str) -> &str {
    match raw.trim().to_ascii_lowercase().as_str() {
        "center" | "-webkit-center" | "-moz-center" => "center",
        "right" | "end" | "-webkit-right" | "-moz-right" => "right",
        "left" | "start" | "-webkit-left" | "-moz-left" => "left",
        "justify" => "justify",
        _ => "left",
    }
}

fn color_rel_lum(c: Color32) -> f32 {
    0.2126_f32 * (c.r() as f32) + 0.7152_f32 * (c.g() as f32) + 0.0722_f32 * (c.b() as f32)
}

fn reconstruct_full_svg_xml(attrs: &[(String, String)], raw_inner: &str) -> String {
    let mut xml = String::from("<svg");
    let mut has_xmlns = false;
    for (k, v) in attrs {
        if k == "xmlns" {
            has_xmlns = true;
        }
        xml.push(' ');
        xml.push_str(k);
        xml.push_str("=\"");
        xml.push_str(&v.replace('"', "'"));
        xml.push('"');
    }
    if !has_xmlns {
        xml.push_str(" xmlns=\"http://www.w3.org/2000/svg\"");
    }
    xml.push('>');
    xml.push_str(raw_inner);
    xml.push_str("</svg>");
    xml
}

#[allow(clippy::too_many_arguments)]
fn emit_sml_node(
    node: &HtmlDomNode,
    elem_info: &ElementMatchInfo,
    indent: usize,
    ctx: &mut EmitContext<'_>,
    ancestors: &[ElementMatchInfo],
    inherited_align: Option<&str>,
    forced_span: Option<usize>,
    out: &mut String,
) {
    if ctx.timed_out {
        return;
    }
    if ctx.emitted_nodes % 64 == 0 && ctx.started_at.elapsed().as_millis() > MAX_TRANSLATE_DURATION_MS {
        ctx.timed_out = true;
        return;
    }
    if indent >= MAX_DOM_DEPTH || ctx.emitted_nodes >= MAX_EMITTED_NODES || out.len() >= MAX_SML_EMIT_BYTES {
        ctx.truncated = true;
        return;
    }
    ctx.emitted_nodes += 1;
    let pad = "    ".repeat(indent);
    match node {
        HtmlDomNode::Text(raw) => {
            let trimmed = collapse_ws(raw);
            if !trimmed.is_empty() {
                out.push_str(&format!("{}\"{}\"\n", pad, escape_sml_string(&trimmed)));
            }
        }
        HtmlDomNode::Element {
            tag,
            attrs,
            children,
        } => {
            if is_non_rendered_html_element(tag, attrs) {
                return;
            }

            let in_search_form = ancestors
                .iter()
                .any(|a| is_search_form_element(&a.tag, &a.attrs));
            if in_search_form {
                // Skip hidden file-picker & JS-only non-submit chrome inside search forms
                if tag == "input"
                    && attrs
                        .iter()
                        .any(|(k, v)| k == "type" && v.eq_ignore_ascii_case("file"))
                {
                    return;
                }
                if tag == "button" {
                    let is_js_btn = attrs
                        .iter()
                        .any(|(k, v)| k == "type" && v.eq_ignore_ascii_case("button"));
                    let has_href = attrs.iter().any(|(k, _)| k == "href");
                    if is_js_btn && !has_href {
                        return;
                    }
                }
            }

            // `<noscript>` fallback image rescue: only emit `<img>` children whose `src` was NOT already emitted!
            if tag == "noscript" {
                for nchild in children {
                    if let HtmlDomNode::Element {
                        tag: ctag,
                        attrs: cattrs,
                        children: cchildren,
                    } = nchild
                    {
                        if ctag == "img" || ctag == "picture" {
                            if let Some(ns_src) = extract_best_image_src(
                                cattrs,
                                cchildren,
                                ctx.base,
                                ctx.deferred_images,
                            ) {
                                if !ctx.emitted_img_srcs.contains(&ns_src) {
                                    let sub_info =
                                        build_elem_match_info(ctag, cattrs, 0, 1, &[]);
                                    emit_sml_node(
                                        nchild,
                                        &sub_info,
                                        indent,
                                        ctx,
                                        ancestors,
                                        inherited_align,
                                        forced_span,
                                        out,
                                    );
                                }
                            }
                        }
                    }
                }
                return;
            }

            let pending_bg_hint = ctx.inherited_bg_hint.take();

            if is_skip_to_content_anchor(tag, attrs, children) {
                return;
            }

            let inline_style = attrs
                .iter()
                .find(|(k, _)| k == "style")
                .map(|(_, v)| v.as_str());
            let matched_css = ctx.css_sheet.compute_style(elem_info, ancestors, inline_style);

            if is_css_visually_hidden(&matched_css) {
                return;
            }

            let id_opt = elem_info.id.as_deref();
            let classes = &elem_info.classes;

            // Special handling for `<nav>` or horizontal navigation `<ul>` / `.w3-bar` -> horizontal `navbar`!
            let is_nav_token = |tok: &str| {
                matches!(
                    tok,
                    "nav"
                        | "navbar"
                        | "nav-bar"
                        | "menu"
                        | "menubar"
                        | "nav-links"
                        | "navigation"
                        | "top-nav"
                        | "topnav"
                        | "top-bar"
                        | "topbar"
                        | "main-nav"
                        | "mainnav"
                        | "site-nav"
                        | "header-nav"
                        | "header-links"
                        | "w3-bar"
                )
            };
            let is_nav_class = (tag == "ul"
                || (tag == "div"
                    && !node_contains_image_descendant(node, ctx.base, ctx.deferred_images)))
                && (classes.iter().any(|c| is_nav_token(c.as_str()))
                    || id_opt
                        .map(|id| is_nav_token(&id.to_ascii_lowercase()))
                        .unwrap_or(false));
            let is_horizontal_ul = tag == "ul" && {
                let ul_flex = matched_css
                    .get("display")
                    .map(|d| d.contains("flex") || d.contains("inline"))
                    .unwrap_or(false)
                    || matched_css
                        .get("list-style")
                        .or_else(|| matched_css.get("list-style-type"))
                        .map(|ls| ls.contains("none"))
                        .unwrap_or(false);
                let elem_children: Vec<&HtmlDomNode> = children
                    .iter()
                    .filter(|c| matches!(c, HtmlDomNode::Element { .. }))
                    .collect();
                let all_short_link_lis = (2..=20).contains(&elem_children.len())
                    && elem_children.iter().all(|c| {
                        if let HtmlDomNode::Element {
                            tag: ctag,
                            children: l_children,
                            ..
                        } = c
                        {
                            if ctag != "li" {
                                return false;
                            }
                            let inner_elems: Vec<&HtmlDomNode> = l_children
                                .iter()
                                .filter(|ic| matches!(ic, HtmlDomNode::Element { .. }))
                                .collect();
                            let txt = collect_plain_text(l_children, false);
                            inner_elems.len() == 1
                                && matches!(
                                    inner_elems[0],
                                    HtmlDomNode::Element { tag: itag, .. } if itag == "a"
                                )
                                && !txt.is_empty()
                                && txt.chars().count() <= 28
                        } else {
                            false
                        }
                    });
                (ul_flex && all_short_link_lis) || (indent <= 3 && all_short_link_lis)
            };

            let inside_sidebar = ancestors.iter().any(|a| {
                a.tag == "aside"
                    || a.classes.iter().any(|c| c.contains("sidebar"))
                    || a.id
                        .as_deref()
                        .map(|id| id.to_ascii_lowercase().contains("sidebar"))
                        .unwrap_or(false)
            });

            if !inside_sidebar && (tag == "nav" || is_nav_class || is_horizontal_ul) && forced_span.is_none() {
                let mut nav_links = Vec::new();
                extract_nav_links(children, false, false, ctx.base, &mut nav_links);
                if (2..=20).contains(&nav_links.len()) {
                    if !nav_links.iter().any(|(_, _, act)| *act) {
                        let base_str = ctx.base.map(|b| b.as_str()).unwrap_or("");
                        let is_root = ctx
                            .base
                            .map(|b| {
                                let p = b.path();
                                p.is_empty()
                                    || p == "/"
                                    || p.ends_with("/index.html")
                                    || p.ends_with("/index.htm")
                            })
                            .unwrap_or(true);
                        let mut matched_any = false;
                        if !base_str.is_empty() {
                            for (_, href, act) in &mut nav_links {
                                if !href.is_empty() && href == base_str {
                                    *act = true;
                                    matched_any = true;
                                    break;
                                }
                            }
                        }
                        if !matched_any && is_root {
                            if let Some((_, _, act)) = nav_links
                                .iter_mut()
                                .find(|(lbl, _, _)| lbl.trim().eq_ignore_ascii_case("home"))
                            {
                                *act = true;
                            }
                        }
                    }

                    let is_breadcrumb_nav = classes.iter().any(|c| c.contains("breadcrumb"))
                        || attrs.iter().any(|(k, v)| {
                            k == "aria-label" && v.to_ascii_lowercase().contains("breadcrumb")
                        })
                        || ancestors
                            .iter()
                            .any(|a| a.classes.iter().any(|c| c.contains("breadcrumb")));
                    let nav_align = if is_breadcrumb_nav { "left" } else { "center" };

                    let mut nav_hdr = format!("{}navbar (align: \"{}\"", pad, nav_align);
                    let nav_bg_hex = matched_css
                        .get("background-color")
                        .or_else(|| matched_css.get("background"))
                        .and_then(|v| extract_css_colors(v).0)
                        .map(color_to_hex)
                        .or_else(|| pending_bg_hint.clone());
                    if let Some(bg_hex) = nav_bg_hex {
                        nav_hdr.push_str(&format!(
                            ", background: \"{}\"",
                            escape_sml_string(&bg_hex)
                        ));
                    }
                    nav_hdr.push_str(") {\n");
                    out.push_str(&nav_hdr);
                    for (lbl, href, active) in nav_links {
                        out.push_str(&format!(
                            "{}    nav_link \"{}\" (href: \"{}\"{})\n",
                            pad,
                            escape_sml_string(&lbl),
                            escape_sml_string(&href),
                            if active { ", active: \"true\"" } else { "" }
                        ));
                    }
                    out.push_str(&format!("{}}}\n", pad));
                    return;
                }
            }

            let mut sml_kind = map_html_tag_to_sml(tag);
            if sml_kind == "navbar" && inside_sidebar {
                sml_kind = "div";
            }

            // Dedicated handling for `<svg>` — crisp vector UI icons OR temp-recoded PNG rasterization for illustrations/logos!
            if sml_kind == "svg" {
                let raw_svg = children
                    .iter()
                    .filter_map(|c| match c {
                        HtmlDomNode::Text(t) => Some(t.as_str()),
                        _ => None,
                    })
                    .collect::<Vec<_>>()
                    .join("");
                let vb_full = parse_svg_viewbox_full(attrs);
                let anc_w = ancestors
                    .iter()
                    .rev()
                    .take(2)
                    .find_map(|a| extract_inline_style_px(&a.attrs, "width"));
                let anc_h = ancestors
                    .iter()
                    .rev()
                    .take(2)
                    .find_map(|a| extract_inline_style_px(&a.attrs, "height"));
                let svg_css_pct_w = matched_css
                    .get("width")
                    .map(|v| v.trim())
                    .filter(|v| v.ends_with('%'));
                let attr_w = attrs
                    .iter()
                    .find(|(k, _)| k == "width")
                    .and_then(|(_, v)| parse_explicit_non_pct_px(v))
                    .or_else(|| {
                        matched_css
                            .get("width")
                            .and_then(|v| parse_explicit_non_pct_px(v))
                    })
                    .or(anc_w);
                let attr_h = attrs
                    .iter()
                    .find(|(k, _)| k == "height")
                    .and_then(|(_, v)| parse_explicit_non_pct_px(v))
                    .or_else(|| {
                        matched_css
                            .get("height")
                            .and_then(|v| parse_explicit_non_pct_px(v))
                    })
                    .or(anc_h);

                if attr_w == Some(0.0_f32) || attr_h == Some(0.0_f32) {
                    return;
                }

                // Material Symbols (`viewBox="0 -960 960 960"`) and unsized square icon viewBoxes default to 20x20px
                let vb_icon_fallback = match vb_full {
                    Some((_, min_y, vw, vh))
                        if min_y < 0.0_f32 || ((vw - vh).abs() < 1.0_f32 && vw >= 96.0_f32) =>
                    {
                        Some((20.0_f32, 20.0_f32))
                    }
                    Some((_, _, vw, vh)) => Some((vw, vh)),
                    None => None,
                };

                let w = attr_w
                    .or_else(|| vb_icon_fallback.map(|(vw, _)| vw))
                    .unwrap_or(20.0_f32);
                let h = attr_h
                    .or_else(|| vb_icon_fallback.map(|(_, vh)| vh))
                    .unwrap_or(20.0_f32);
                let aria_lbl = attrs
                    .iter()
                    .find(|(k, _)| k == "aria-label" || k == "alt" || k == "title")
                    .map(|(_, v)| v.clone())
                    .or_else(|| extract_svg_title(&raw_svg));

                let anc_has_gbwa = ancestors.iter().any(|a| {
                    a.id.as_deref() == Some("gbwa")
                        || a.classes.iter().any(|c| c == "gb_d" || c == "gb_h")
                });
                let anc_has_link = ancestors.iter().any(|a| a.tag == "a");
                let lower_svg = raw_svg.to_ascii_lowercase();
                let lower_lbl = aria_lbl.as_deref().unwrap_or("").to_ascii_lowercase();

                let icon_hint = if anc_has_gbwa
                    || lower_lbl.contains("apps")
                    || lower_svg.contains("m6,8c1.1")
                {
                    Some("apps")
                } else if lower_svg.contains("15.5 14h") || lower_lbl.contains("search") {
                    Some("search")
                } else if lower_lbl.contains("voice") || lower_lbl.contains("mic") {
                    Some("mic")
                } else if lower_lbl.contains("camera") || lower_lbl.contains("lens") {
                    Some("camera")
                } else if lower_svg.contains("m3 18h18") || lower_lbl.contains("menu") {
                    Some("menu")
                } else if lower_svg.contains("19 6.41")
                    || lower_lbl.contains("clear")
                    || lower_lbl.contains("close")
                {
                    Some("close")
                } else {
                    None
                };

                let has_drawable = svg_raw_has_drawable_shapes(&lower_svg);
                if !has_drawable && icon_hint.is_none() {
                    return;
                }
                let is_aria_hidden = attrs
                    .iter()
                    .any(|(k, v)| k == "aria-hidden" && v.eq_ignore_ascii_case("true"));
                // Skip standalone decorative icons inside search forms (search pill already renders 🔍)
                if !anc_has_link
                    && (in_search_form || (is_aria_hidden && aria_lbl.is_none()))
                    && w <= 36.0_f32
                    && h <= 36.0_f32
                {
                    return;
                }

                // Rasterize & recode larger non-icon SVGs (`> 40px` or `%`-width with drawable shapes) into temp PNG!
                if icon_hint.is_none()
                    && ctx.svg_recodes < MAX_SVG_RECODES
                    && (w > 40.0_f32 || h > 40.0_f32 || svg_css_pct_w.is_some())
                    && (lower_svg.contains("<path")
                        || lower_svg.contains("<circle")
                        || lower_svg.contains("<rect")
                        || lower_svg.contains("<polygon"))
                {
                    ctx.svg_recodes += 1;
                    let full_svg = reconstruct_full_svg_xml(attrs, &raw_svg);
                    let dest_png = cache_path_for_source(&format!("svg_v2:{}", full_svg));
                    let recoded_ok = dest_png.is_file()
                        || decode_and_recode_bytes_to_temp(
                            full_svg.as_bytes(),
                            "image/svg+xml",
                            &dest_png,
                        )
                        .is_ok();
                    if recoded_ok {
                        let p_str = dest_png.display().to_string();
                        ctx.emitted_img_srcs.insert(p_str.clone());
                        let svg_align = matched_css
                            .get("text-align")
                            .map(|ta| normalize_css_text_align(ta))
                            .or_else(|| {
                                if matched_css.get("margin-left").map(|s| s.trim()) == Some("auto")
                                    && matched_css.get("margin-right").map(|s| s.trim())
                                        == Some("auto")
                                {
                                    Some("center")
                                } else {
                                    None
                                }
                            })
                            .or(inherited_align);
                        if let Some(pct_w) = svg_css_pct_w {
                            out.push_str(&format!(
                                "{}image (src: \"{}\", width: \"{}\"",
                                pad,
                                escape_sml_string(&p_str),
                                escape_sml_string(pct_w)
                            ));
                        } else {
                            let scale = (640.0_f32 / w.max(h).max(1.0_f32)).min(1.0_f32);
                            let rw = (w * scale).max(24.0_f32);
                            let rh = (h * scale).max(24.0_f32);
                            out.push_str(&format!(
                                "{}image (src: \"{}\", width: \"{:.0}\", height: \"{:.0}\"",
                                pad,
                                escape_sml_string(&p_str),
                                rw,
                                rh
                            ));
                        }
                        if let Some(lbl) = &aria_lbl {
                            if !lbl.is_empty() {
                                out.push_str(&format!(", alt: \"{}\"", escape_sml_string(lbl)));
                            }
                        }
                        if let Some(al) = svg_align {
                            out.push_str(&format!(", align: \"{}\"", escape_sml_string(al)));
                        }
                        if let Some(sp) = forced_span {
                            out.push_str(&format!(", span: \"{}\"", sp));
                        }
                        out.push_str(")\n");
                        return;
                    }
                }

                out.push_str(&format!("{}svg", pad));
                if let Some(lbl) = &aria_lbl {
                    if !lbl.is_empty() {
                        out.push_str(&format!(" \"{}\"", escape_sml_string(lbl)));
                    }
                }
                out.push_str(&format!(
                    " (width: \"{:.0}\", height: \"{:.0}\", icon: \"{}\")\n",
                    w.clamp(14.0_f32, 320.0_f32),
                    h.clamp(14.0_f32, 180.0_f32),
                    icon_hint.unwrap_or("vector")
                ));
                return;
            }

            // Dedicated handling for `<img>` and `<picture>` (with deferred JS base64 + temp recoding!)
            if sml_kind == "image" {
                if let Some(best_src) =
                    extract_best_image_src(attrs, children, ctx.base, ctx.deferred_images)
                {
                    ctx.emitted_img_srcs.insert(best_src.clone());
                    let mut img_attrs: Vec<(String, String)> = vec![("src".into(), best_src)];
                    let alt = attrs
                        .iter()
                        .find(|(k, _)| k == "alt" || k == "title")
                        .map(|(_, v)| v.clone())
                        .or_else(|| {
                            children.iter().find_map(|c| {
                                if let HtmlDomNode::Element {
                                    tag: ctag,
                                    attrs: cattrs,
                                    ..
                                } = c
                                {
                                    if ctag == "img" {
                                        return cattrs
                                            .iter()
                                            .find(|(k, _)| k == "alt" || k == "title")
                                            .map(|(_, v)| v.clone());
                                    }
                                }
                                None
                            })
                        });
                    if let Some(a) = alt {
                        if !a.trim().is_empty() {
                            img_attrs.push(("alt".into(), a));
                        }
                    }
                    let child_img_attrs = children.iter().find_map(|c| {
                        if let HtmlDomNode::Element {
                            tag: ctag,
                            attrs: cattrs,
                            ..
                        } = c
                        {
                            if ctag == "img" {
                                return Some(cattrs.as_slice());
                            }
                        }
                        None
                    });

                    let css_pct_w = matched_css
                        .get("width")
                        .map(|v| v.trim())
                        .filter(|v| v.ends_with('%'));
                    let css_auto_h = matched_css
                        .get("height")
                        .map(|v| v.trim().eq_ignore_ascii_case("auto"))
                        .unwrap_or(false);

                    for dim in ["width", "height"] {
                        if dim == "width" {
                            if let Some(pct_w) = css_pct_w {
                                img_attrs.push(("width".into(), pct_w.to_string()));
                                continue;
                            }
                        } else if css_pct_w.is_some() || css_auto_h {
                            // Responsive CSS `width: 100%` or `height: auto` scales aspect ratio automatically
                            continue;
                        }

                        let direct_or_child_attr = attrs
                            .iter()
                            .find(|(k, _)| k == dim)
                            .map(|(_, v)| v.as_str())
                            .or_else(|| {
                                child_img_attrs.and_then(|cattrs| {
                                    cattrs
                                        .iter()
                                        .find(|(k, _)| k == dim)
                                        .map(|(_, v)| v.as_str())
                                })
                            });
                        if let Some(dv) = direct_or_child_attr {
                            let dvt = dv.trim();
                            if !dvt.is_empty() && dvt != "0" && dvt != "1" {
                                img_attrs.push((dim.into(), dvt.to_string()));
                            }
                        } else if let Some(css_dim) = matched_css.get(dim) {
                            let cdt = css_dim.trim();
                            if cdt != "auto" && cdt != "0" && cdt != "0px" {
                                if cdt.ends_with('%') {
                                    img_attrs.push((dim.into(), cdt.to_string()));
                                } else if let Some(px) = parse_css_px(cdt, 16.0_f32, 800.0_f32) {
                                    if px >= 12.0_f32 {
                                        img_attrs.push((dim.into(), format!("{:.0}", px)));
                                    }
                                }
                            }
                        } else if let Some(child_px) =
                            child_img_attrs.and_then(|cattrs| extract_inline_style_px(cattrs, dim))
                        {
                            if child_px >= 12.0_f32 {
                                img_attrs.push((dim.into(), format!("{:.0}", child_px)));
                            }
                        }
                    }

                    let in_header_brand_link = ancestors.iter().any(|a| a.tag == "header")
                        && ancestors.iter().any(|a| a.tag == "a");
                    if !in_header_brand_link
                        && ancestors.iter().any(|a| {
                            a.tag == "header"
                                || a.tag == "figure"
                                || a.classes.iter().any(|c| {
                                    c.contains("hero")
                                        || c.contains("banner")
                                        || c.contains("media-block")
                                        || c.contains("teaser__image")
                                })
                        })
                        && !img_attrs.iter().any(|(k, _)| k == "width")
                    {
                        img_attrs.push(("width".into(), "100%".into()));
                    }
                    if let Some(rad_px) = matched_css
                        .get("border-radius")
                        .and_then(|r| parse_css_px(r, 16.0_f32, 200.0_f32))
                    {
                        if rad_px >= 2.0_f32 {
                            img_attrs.push(("radius".into(), format!("{:.0}", rad_px)));
                        }
                    }
                    if let Some(of) = matched_css.get("object-fit") {
                        let ofl = of.trim().to_ascii_lowercase();
                        if matches!(ofl.as_str(), "cover" | "contain" | "fill") {
                            img_attrs.push(("fit".into(), ofl));
                        }
                    }
                    let img_align = matched_css
                        .get("text-align")
                        .map(|ta| normalize_css_text_align(ta))
                        .or_else(|| {
                            if matched_css.get("margin-left").map(|s| s.trim()) == Some("auto")
                                && matched_css.get("margin-right").map(|s| s.trim()) == Some("auto")
                            {
                                Some("center")
                            } else {
                                None
                            }
                        })
                        .or(inherited_align);
                    if let Some(al) = img_align {
                        img_attrs.push(("align".into(), al.to_string()));
                    }
                    if let Some(sp) = forced_span {
                        let span_12 = infer_column_span_12(classes, &matched_css, sp);
                        img_attrs.push(("span".into(), span_12.to_string()));
                    }
                    out.push_str(&format!("{}image (", pad));
                    for (i, (ak, av)) in img_attrs.iter().enumerate() {
                        if i > 0 {
                            out.push_str(", ");
                        }
                        out.push_str(&format!("{}: \"{}\"", ak, escape_sml_string(av)));
                    }
                    out.push_str(")\n");
                }
                return;
            }

            // Classify `<div>` as page wrapper (`container`), `card`, or CSS Grid / Flex layout!
            if sml_kind == "div" {
                let is_page_wrapper = classes.iter().any(|c| {
                    matches!(
                        c.as_str(),
                        "container"
                            | "container-fluid"
                            | "wrapper"
                            | "page"
                            | "page-wrapper"
                            | "site"
                            | "layout"
                            | "w3-main"
                            | "w3-content"
                    )
                });
                let has_card_class = classes.iter().any(|c| {
                    c.contains("card")
                        || c.contains("panel")
                        || c.contains("box")
                        || c.contains("welcome")
                        || c.contains("hero-card")
                        || c == "w3-example"
                        || c == "w3-card"
                        || c == "w3-card-2"
                        || c == "w3-card-4"
                });
                let has_card_css = !is_page_wrapper
                    && (matched_css.contains_key("background")
                        || matched_css.contains_key("background-color"))
                    && (matched_css.contains_key("border-radius")
                        || matched_css.contains_key("box-shadow")
                        || matched_css.contains_key("border-left-width")
                        || matched_css.contains_key("border-width"));
                if is_page_wrapper && forced_span.is_none() {
                    sml_kind = "container";
                } else if !in_search_form && (has_card_class || has_card_css) {
                    sml_kind = "card";
                }
            }

            let mut sml_attrs: HashMap<String, String> = HashMap::new();
            let mut sml_attr_order: Vec<String> = Vec::new();
            fn set_ordered_attr(
                map: &mut HashMap<String, String>,
                order: &mut Vec<String>,
                k: &str,
                v: String,
            ) {
                if !map.contains_key(k) {
                    order.push(k.to_string());
                }
                map.insert(k.to_string(), v);
            }

            if let Some(sp) = forced_span {
                let actual_span = infer_column_span_12(classes, &matched_css, sp);
                set_ordered_attr(
                    &mut sml_attrs,
                    &mut sml_attr_order,
                    "span",
                    actual_span.to_string(),
                );
            }

            let mut title_override: Option<String> = None;
            let mut css_bg_image: Option<String> = None;
            let css_bg_mode = compute_css_bg_mode(&matched_css);

            if tag == "center" {
                set_ordered_attr(&mut sml_attrs, &mut sml_attr_order, "align", "center".into());
            }

            // --- Apply full cascaded CSS properties (`matched_css` already includes inline `style` + specificity!) ---
            if let Some(ff) = matched_css.get("font-family") {
                set_ordered_attr(
                    &mut sml_attrs,
                    &mut sml_attr_order,
                    "font",
                    normalize_font_name(ff).to_string(),
                );
            }
            if let Some(col_raw) = matched_css.get("color") {
                if let Some(c) = parse_css_color(col_raw) {
                    set_ordered_attr(&mut sml_attrs, &mut sml_attr_order, "color", color_to_hex(c));
                }
            }

            // Check BOTH `background-image` AND `background` for `url(...)` (and recode if `data:image/...`!),
            // skipping wrapper `background-image` duplicates when a real `<img>` or `<picture>` descendant exists!
            if !node_has_real_img_tag_descendant(children, ctx.base, ctx.deferred_images) {
                for bg_url_prop in ["background-image", "background"] {
                    if css_bg_image.is_none() {
                        if let Some(raw_bg_v) = matched_css.get(bg_url_prop) {
                            if let Some(u) = extract_css_url(raw_bg_v) {
                                if let Some(norm_u) = normalize_and_recode_image_src(&u, ctx.base) {
                                    ctx.emitted_img_srcs.insert(norm_u.clone());
                                    css_bg_image = Some(norm_u);
                                }
                            }
                        }
                    }
                }
            }

            // Background solid fill + CSS linear/radial gradient color stops!
            let bg_color_source = matched_css
                .get("background")
                .filter(|b| b.to_ascii_lowercase().contains("gradient("))
                .or_else(|| matched_css.get("background-color"))
                .or_else(|| matched_css.get("background"));
            if let Some(bg_raw) = bg_color_source {
                let (c1, c2) = extract_css_colors(bg_raw);
                if let Some(primary) = c1 {
                    set_ordered_attr(
                        &mut sml_attrs,
                        &mut sml_attr_order,
                        "background",
                        color_to_hex(primary),
                    );
                }
                if let Some(grad_end) = c2 {
                    set_ordered_attr(
                        &mut sml_attrs,
                        &mut sml_attr_order,
                        "gradient_to",
                        color_to_hex(grad_end),
                    );
                }
            }

            // Alignment (`text-align`, `justify-content`, or `margin: 0 auto`)
            if let Some(ta) = matched_css.get("text-align") {
                let mapped = normalize_css_text_align(ta);
                set_ordered_attr(&mut sml_attrs, &mut sml_attr_order, "align", mapped.into());
            } else if matched_css.get("margin-left").map(|s| s.trim()) == Some("auto")
                && matched_css.get("margin-right").map(|s| s.trim()) == Some("auto")
                && matched_css.contains_key("max-width")
            {
                // Keep inner text left-aligned, mark container centered on page via `box_align`
                set_ordered_attr(
                    &mut sml_attrs,
                    &mut sml_attr_order,
                    "box_align",
                    "center".into(),
                );
            }
            let is_search_textarea = tag == "textarea"
                && (in_search_form
                    || attrs.iter().any(|(k, v)| {
                        (k == "name" && v == "q")
                            || (k == "role" && v.eq_ignore_ascii_case("combobox"))
                            || (k == "type" && v.eq_ignore_ascii_case("search"))
                            || (k == "rows" && v.trim() == "1")
                            || ((k == "aria-label" || k == "title")
                                && v.to_ascii_lowercase().contains("search"))
                    }));
            if is_search_textarea {
                sml_kind = "input";
            }

            if let Some(jc) = matched_css.get("justify-content") {
                let jl = jc.to_ascii_lowercase();
                if jl.contains("end") || jl.contains("right") {
                    set_ordered_attr(&mut sml_attrs, &mut sml_attr_order, "align", "right".into());
                } else if jl.contains("center") {
                    set_ordered_attr(&mut sml_attrs, &mut sml_attr_order, "align", "center".into());
                } else if jl.contains("between") {
                    set_ordered_attr(
                        &mut sml_attrs,
                        &mut sml_attr_order,
                        "justify",
                        "between".into(),
                    );
                }
            }
            if !sml_attrs.contains_key("align") {
                let is_flex = matched_css
                    .get("display")
                    .map(|d| d.to_ascii_lowercase().contains("flex"))
                    .unwrap_or(false);
                let align_items_center = matched_css
                    .get("align-items")
                    .map(|ai| ai.to_ascii_lowercase().contains("center"))
                    .unwrap_or(false);
                let is_col = matched_css
                    .get("flex-direction")
                    .map(|fd| fd.trim().to_ascii_lowercase().starts_with("column"))
                    .unwrap_or(false);
                let single_rendered_child = children
                    .iter()
                    .filter(|c| is_rendered_element_candidate(c))
                    .count()
                    <= 1;
                let is_flex_center =
                    is_flex && align_items_center && (is_col || single_rendered_child);
                if is_flex_center || is_search_form_element(tag, attrs) {
                    set_ordered_attr(
                        &mut sml_attrs,
                        &mut sml_attr_order,
                        "align",
                        "center".into(),
                    );
                }
            }

            // Typography: `font-size`, `font-weight`, `font-style`, `text-decoration`, `text-transform`
            if let Some(fs) = matched_css.get("font-size") {
                if let Some(px) = parse_css_px(fs, 16.0_f32, 16.0_f32) {
                    set_ordered_attr(
                        &mut sml_attrs,
                        &mut sml_attr_order,
                        "size",
                        format!("{:.1}", px.clamp(9.0_f32, 72.0_f32)),
                    );
                }
            }
            if let Some(fw) = matched_css.get("font-weight") {
                let fwl = fw.trim().to_ascii_lowercase();
                let is_bold = fwl == "bold"
                    || fwl == "bolder"
                    || fwl.parse::<u16>().map(|w| w >= 600).unwrap_or(false);
                if is_bold {
                    set_ordered_attr(&mut sml_attrs, &mut sml_attr_order, "weight", "bold".into());
                }
            }
            if let Some(fst) = matched_css.get("font-style") {
                let fstl = fst.trim().to_ascii_lowercase();
                if fstl == "italic" || fstl == "oblique" {
                    set_ordered_attr(&mut sml_attrs, &mut sml_attr_order, "italic", "true".into());
                }
            }
            if let Some(td) = matched_css
                .get("text-decoration")
                .or_else(|| matched_css.get("text-decoration-line"))
            {
                let tdl = td.to_ascii_lowercase();
                if tdl.contains("underline") {
                    set_ordered_attr(
                        &mut sml_attrs,
                        &mut sml_attr_order,
                        "underline",
                        "true".into(),
                    );
                } else if tdl.contains("none") && sml_kind == "link" {
                    set_ordered_attr(
                        &mut sml_attrs,
                        &mut sml_attr_order,
                        "underline",
                        "false".into(),
                    );
                }
                if tdl.contains("line-through") {
                    set_ordered_attr(&mut sml_attrs, &mut sml_attr_order, "strike", "true".into());
                }
            }
            if let Some(tt) = matched_css.get("text-transform") {
                let ttl = tt.trim().to_ascii_lowercase();
                if matches!(ttl.as_str(), "uppercase" | "lowercase" | "capitalize") {
                    set_ordered_attr(&mut sml_attrs, &mut sml_attr_order, "transform", ttl);
                }
            }
            if let Some(ti_px) = matched_css
                .get("text-indent")
                .and_then(|t| parse_css_px(t, 16.0_f32, 400.0_f32))
            {
                if ti_px >= 4.0_f32 && ti_px <= 240.0_f32 {
                    set_ordered_attr(
                        &mut sml_attrs,
                        &mut sml_attr_order,
                        "indent",
                        format!("{:.0}", ti_px),
                    );
                }
            }
            if let Some(pos_raw) = matched_css.get("position") {
                let pl = pos_raw.trim().to_ascii_lowercase();
                if matches!(pl.as_str(), "sticky" | "fixed" | "relative") {
                    set_ordered_attr(&mut sml_attrs, &mut sml_attr_order, "position", pl);
                }
            }

            // `:hover` rollover styles (`hover_background`, `hover_color`) for interactive elements!
            if matches!(
                sml_kind,
                "button" | "link" | "a" | "input" | "card" | "div"
            ) {
                let hover_css = ctx.css_sheet.compute_hover_style(elem_info, ancestors);
                if let Some(hbg_raw) = hover_css
                    .get("background-color")
                    .or_else(|| hover_css.get("background"))
                {
                    if let Some(hc) = extract_css_colors(hbg_raw).0 {
                        set_ordered_attr(
                            &mut sml_attrs,
                            &mut sml_attr_order,
                            "hover_background",
                            color_to_hex(hc),
                        );
                    }
                }
                if let Some(hcol_raw) = hover_css.get("color") {
                    if let Some(hc) = parse_css_color(hcol_raw) {
                        set_ordered_attr(
                            &mut sml_attrs,
                            &mut sml_attr_order,
                            "hover_color",
                            color_to_hex(hc),
                        );
                    }
                }
            }

            // Box model: `padding`, `margin_y`, `border-radius`, `border`, `border-left`, `box-shadow`, `max-width`
            if let Some(pad_px) = matched_css
                .get("padding-left")
                .or_else(|| matched_css.get("padding"))
                .and_then(|p| parse_css_px(p, 16.0_f32, 800.0_f32))
            {
                if pad_px >= 2.0_f32 && pad_px <= 96.0_f32 {
                    set_ordered_attr(
                        &mut sml_attrs,
                        &mut sml_attr_order,
                        "padding",
                        format!("{:.0}", pad_px.min(28.0_f32)),
                    );
                }
            }
            let mt_px = matched_css
                .get("margin-top")
                .and_then(|m| parse_css_px(m, 16.0_f32, 800.0_f32))
                .unwrap_or(0.0_f32);
            let mb_px = matched_css
                .get("margin-bottom")
                .and_then(|m| parse_css_px(m, 16.0_f32, 800.0_f32))
                .unwrap_or(0.0_f32);
            let max_my = mt_px.max(mb_px);
            if max_my >= 6.0_f32 && max_my <= 80.0_f32 {
                set_ordered_attr(
                    &mut sml_attrs,
                    &mut sml_attr_order,
                    "margin_y",
                    format!("{:.0}", max_my),
                );
            }
            if let Some(rad_px) = matched_css
                .get("border-radius")
                .and_then(|r| parse_css_px(r, 16.0_f32, 200.0_f32))
            {
                set_ordered_attr(
                    &mut sml_attrs,
                    &mut sml_attr_order,
                    "radius",
                    format!("{:.0}", rad_px.clamp(0.0_f32, 64.0_f32)),
                );
            } else if css_bg_image.is_some() || matched_css.contains_key("background") || matched_css.contains_key("background-color") {
                if matches!(sml_kind, "div" | "section" | "aside" | "article" | "header" | "footer" | "panel" | "card") {
                    set_ordered_attr(&mut sml_attrs, &mut sml_attr_order, "radius", "0".into());
                }
            }
            let explicit_border_none = matched_css
                .get("border")
                .or_else(|| matched_css.get("border-style"))
                .map(|b| {
                    let bl = b.trim().to_ascii_lowercase();
                    bl == "none" || bl == "0" || bl == "0px"
                })
                .unwrap_or(false);
            if explicit_border_none {
                set_ordered_attr(&mut sml_attrs, &mut sml_attr_order, "border_width", "0".into());
                set_ordered_attr(&mut sml_attrs, &mut sml_attr_order, "border_color", "transparent".into());
            } else if let Some(bw_px) = matched_css
                .get("border-width")
                .and_then(|w| parse_css_px(w, 16.0_f32, 100.0_f32))
            {
                if bw_px <= 0.0_f32 {
                    set_ordered_attr(&mut sml_attrs, &mut sml_attr_order, "border_width", "0".into());
                    set_ordered_attr(&mut sml_attrs, &mut sml_attr_order, "border_color", "transparent".into());
                } else {
                    set_ordered_attr(
                        &mut sml_attrs,
                        &mut sml_attr_order,
                        "border_width",
                        format!("{:.1}", bw_px.min(12.0_f32)),
                    );
                    if let Some(bc) = matched_css
                        .get("border-color")
                        .and_then(|c| parse_css_color(c))
                    {
                        set_ordered_attr(
                            &mut sml_attrs,
                            &mut sml_attr_order,
                            "border_color",
                            color_to_hex(bc),
                        );
                    }
                }
            }
            if let Some(blw_px) = matched_css
                .get("border-left-width")
                .and_then(|w| parse_css_px(w, 16.0_f32, 100.0_f32))
            {
                if blw_px >= 2.0_f32 {
                    set_ordered_attr(
                        &mut sml_attrs,
                        &mut sml_attr_order,
                        "border_left_width",
                        format!("{:.1}", blw_px.min(16.0_f32)),
                    );
                    if let Some(blc) = matched_css
                        .get("border-left-color")
                        .and_then(|c| parse_css_color(c))
                    {
                        set_ordered_attr(
                            &mut sml_attrs,
                            &mut sml_attr_order,
                            "border_left_color",
                            color_to_hex(blc),
                        );
                    }
                }
            }
            if let Some(bs) = matched_css.get("box-shadow") {
                if !bs.trim().eq_ignore_ascii_case("none") {
                    set_ordered_attr(&mut sml_attrs, &mut sml_attr_order, "shadow", "true".into());
                }
            }
            if let Some(mw_raw) = matched_css.get("max-width") {
                if !mw_raw.trim().ends_with('%') {
                    if let Some(mw_px) = parse_css_px(mw_raw, 16.0_f32, 1120.0_f32) {
                        if (120.0_f32..=1400.0_f32).contains(&mw_px) {
                            set_ordered_attr(
                                &mut sml_attrs,
                                &mut sml_attr_order,
                                "max_width",
                                format!("{:.0}", mw_px),
                            );
                        }
                    }
                }
            }
            if let Some(ls) = matched_css
                .get("list-style")
                .or_else(|| matched_css.get("list-style-type"))
            {
                if ls.to_ascii_lowercase().contains("none") {
                    set_ordered_attr(
                        &mut sml_attrs,
                        &mut sml_attr_order,
                        "list_style",
                        "none".into(),
                    );
                }
            }

            // Detect button-styled `<a>` links (`class="btn..."`, `.w3-btn`, `role="button"`, Sign-in links, or CSS background + padding/radius)
            if sml_kind == "link" {
                let is_btn_class = classes.iter().any(|c| {
                    c == "btn"
                        || c.starts_with("btn-")
                        || c == "w3-btn"
                        || c == "w3-button"
                        || c == "ws-btn"
                        || c.contains("button")
                        || c.contains("cta")
                });
                let is_role_btn = attrs
                    .iter()
                    .any(|(k, v)| k == "role" && v.eq_ignore_ascii_case("button"));
                let is_signin_btn = attrs.iter().any(|(k, v)| {
                    k == "href"
                        && (v.contains("ServiceLogin")
                            || v.contains("/signin")
                            || v.contains("/login"))
                }) && collect_plain_text(children, false)
                    .to_ascii_lowercase()
                    .contains("sign in");
                let is_btn_css = sml_attrs.contains_key("background")
                    && (matched_css.contains_key("padding")
                        || matched_css.contains_key("padding-left")
                        || matched_css.contains_key("border-radius"));
                if is_btn_class || is_role_btn || is_signin_btn || is_btn_css {
                    set_ordered_attr(
                        &mut sml_attrs,
                        &mut sml_attr_order,
                        "variant",
                        "button".into(),
                    );
                    if is_signin_btn && !sml_attrs.contains_key("background") {
                        set_ordered_attr(
                            &mut sml_attrs,
                            &mut sml_attr_order,
                            "background",
                            "#1a73e8".into(),
                        );
                        set_ordered_attr(
                            &mut sml_attrs,
                            &mut sml_attr_order,
                            "color",
                            "#ffffff".into(),
                        );
                    }
                }
            }

            for (k, v) in attrs {
                match k.as_str() {
                    "style" => {}
                    "align" => {
                        set_ordered_attr(
                            &mut sml_attrs,
                            &mut sml_attr_order,
                            "align",
                            v.to_ascii_lowercase(),
                        );
                    }
                    "face" if tag == "font" => {
                        set_ordered_attr(
                            &mut sml_attrs,
                            &mut sml_attr_order,
                            "font",
                            normalize_font_name(v).to_string(),
                        );
                    }
                    "color" if tag == "font" => {
                        if let Some(c) = parse_css_color(v) {
                            set_ordered_attr(
                                &mut sml_attrs,
                                &mut sml_attr_order,
                                "color",
                                color_to_hex(c),
                            );
                        }
                    }
                    "bgcolor" => {
                        if !sml_attrs.contains_key("background") {
                            if let Some(c) = parse_css_color(v) {
                                set_ordered_attr(
                                    &mut sml_attrs,
                                    &mut sml_attr_order,
                                    "background",
                                    color_to_hex(c),
                                );
                            }
                        }
                    }
                    "href" | "src" | "poster" | "action" | "data" => {
                        let resolved = if k == "src" || k == "poster" {
                            normalize_and_recode_image_src(v, ctx.base)
                                .unwrap_or_else(|| resolve_url_against_base(v, ctx.base))
                        } else {
                            resolve_url_against_base(v, ctx.base)
                        };
                        set_ordered_attr(&mut sml_attrs, &mut sml_attr_order, k, resolved);
                    }
                    "alt" | "type" | "value" | "placeholder" | "name" | "id" | "min" | "max"
                    | "step" | "low" | "high" | "optimum" | "start" | "cite" | "datetime"
                    | "width" | "height" | "colspan" | "rowspan" | "open" | "checked"
                    | "disabled" | "readonly" | "required" | "reversed" | "controls" | "loop"
                    | "target" | "download" | "for" | "method" | "coords" | "shape" | "size"
                    | "border" | "cellpadding" | "cellspacing" | "nowrap" | "valign" | "role"
                    | "viewbox" => {
                        if k == "size" && tag == "input" {
                            set_ordered_attr(
                                &mut sml_attrs,
                                &mut sml_attr_order,
                                "char_size",
                                v.clone(),
                            );
                        } else if k == "size"
                            && tag != "select"
                            && sml_attrs.contains_key("size")
                        {
                            // Keep CSS font-size
                        } else {
                            set_ordered_attr(&mut sml_attrs, &mut sml_attr_order, k, v.clone());
                        }
                    }
                    "aria-label" => {
                        if !sml_attrs.contains_key("alt") {
                            set_ordered_attr(&mut sml_attrs, &mut sml_attr_order, "alt", v.clone());
                        }
                    }
                    "title" | "label" => {
                        if sml_kind == "abbr" || sml_kind == "optgroup" {
                            set_ordered_attr(&mut sml_attrs, &mut sml_attr_order, k, v.clone());
                        } else if !matches!(
                            sml_kind,
                            "link" | "span" | "div" | "card" | "container" | "input"
                        ) {
                            title_override = Some(v.clone());
                        }
                    }
                    _ => {}
                }
            }

            if is_search_textarea {
                set_ordered_attr(&mut sml_attrs, &mut sml_attr_order, "type", "search".into());
                if !sml_attrs.contains_key("width") {
                    set_ordered_attr(&mut sml_attrs, &mut sml_attr_order, "width", "520".into());
                }
                let empty_ph = sml_attrs
                    .get("placeholder")
                    .map(|p| p.trim().is_empty())
                    .unwrap_or(true);
                if empty_ph {
                    set_ordered_attr(
                        &mut sml_attrs,
                        &mut sml_attr_order,
                        "placeholder",
                        "Search…".into(),
                    );
                }
            }

            // Inherit readable foreground color when inside an inverted dark/light section (e.g. `.hero` `#3d3d3d`)
            let inside_inverted_dark = ctx.is_dark_site
                || ctx
                    .inherited_fg_stack
                    .last()
                    .and_then(|h| parse_css_color(h))
                    .map(|c| color_rel_lum(c) > 180.0_f32)
                    .unwrap_or(false);
            if !matches!(
                sml_kind,
                "input" | "button" | "link" | "image" | "svg" | "divider" | "br"
            ) && !sml_attrs.contains_key("color")
            {
                if let Some(inh_fg) = ctx.inherited_fg_stack.last().cloned() {
                    set_ordered_attr(&mut sml_attrs, &mut sml_attr_order, "color", inh_fg);
                }
            }

            let pushed_fg_for_children: Option<String> = sml_attrs
                .get("background")
                .and_then(|bh| parse_css_color(bh))
                .and_then(|bg_c| {
                    if bg_c.a() < 120 {
                        return None;
                    }
                    let bg_lum = color_rel_lum(bg_c);
                    if !ctx.is_dark_site && bg_lum < 95.0_f32 {
                        Some(
                            sml_attrs
                                .get("color")
                                .cloned()
                                .unwrap_or_else(|| "#ffffff".to_string()),
                        )
                    } else if ctx.is_dark_site && bg_lum > 175.0_f32 {
                        Some(
                            sml_attrs
                                .get("color")
                                .cloned()
                                .unwrap_or_else(|| "#202124".to_string()),
                        )
                    } else {
                        None
                    }
                });

            // Contrast & Theme Readability Guard for interactive controls (`input`, `button`, `link`)
            if matches!(sml_kind, "input" | "button" | "link") {
                let itype_lower = sml_attrs
                    .get("type")
                    .map(|t| t.to_ascii_lowercase())
                    .unwrap_or_default();
                let is_submit_like_input = sml_kind == "input"
                    && matches!(itype_lower.as_str(), "submit" | "reset" | "button");
                let is_text_input = sml_kind == "input" && !is_submit_like_input;

                if is_text_input && !ctx.is_dark_site {
                    if let Some(bg_hex) = sml_attrs.get("background").cloned() {
                        if let Some(bg_c) = parse_css_color(&bg_hex) {
                            if color_rel_lum(bg_c) < 120.0_f32 {
                                sml_attrs.remove("background");
                                sml_attr_order.retain(|k| k != "background");
                            }
                        }
                    }
                    if let Some(fg_hex) = sml_attrs.get("color").cloned() {
                        if let Some(fg_c) = parse_css_color(&fg_hex) {
                            if color_rel_lum(fg_c) > 195.0_f32 {
                                set_ordered_attr(
                                    &mut sml_attrs,
                                    &mut sml_attr_order,
                                    "color",
                                    "#202124".into(),
                                );
                            }
                        }
                    }
                } else if sml_kind == "button"
                    || is_submit_like_input
                    || (sml_kind == "link"
                        && (sml_attrs.get("variant").map(|v| v.as_str()) == Some("button")
                            || sml_attrs.contains_key("background")))
                {
                    if let Some(bg_hex) = sml_attrs.get("background").cloned() {
                        if let Some(bg_c) = parse_css_color(&bg_hex) {
                            if bg_c.a() >= 96 {
                                let bg_lum = color_rel_lum(bg_c);
                                let fg_ok = sml_attrs
                                    .get("color")
                                    .and_then(|fh| parse_css_color(fh))
                                    .map(|fc| (color_rel_lum(fc) - bg_lum).abs() >= 72.0_f32)
                                    .unwrap_or(false);
                                if !fg_ok {
                                    let safe_fg = if bg_lum > 135.0_f32 {
                                        "#202124"
                                    } else {
                                        "#ffffff"
                                    };
                                    set_ordered_attr(
                                        &mut sml_attrs,
                                        &mut sml_attr_order,
                                        "color",
                                        safe_fg.into(),
                                    );
                                }
                            }
                        }
                    }
                } else if sml_kind == "link" {
                    if let Some(fg_hex) = sml_attrs.get("color").cloned() {
                        if let Some(fg_c) = parse_css_color(&fg_hex) {
                            let fg_lum = color_rel_lum(fg_c);
                            if !inside_inverted_dark && fg_lum > 205.0_f32 {
                                set_ordered_attr(
                                    &mut sml_attrs,
                                    &mut sml_attr_order,
                                    "color",
                                    "#1a0dab".into(),
                                );
                            } else if inside_inverted_dark && fg_lum < 50.0_f32 {
                                set_ordered_attr(
                                    &mut sml_attrs,
                                    &mut sml_attr_order,
                                    "color",
                                    "#8ab4f8".into(),
                                );
                            }
                        }
                    }
                }
            }

            let effective_align = sml_attrs
                .get("align")
                .map(|s| s.as_str())
                .or(inherited_align)
                .map(|s| s.to_string());

            let mut child_ancestors = ancestors.to_vec();
            child_ancestors.push(elem_info.clone());

            let mut visible_children_with_css: Vec<(&HtmlDomNode, HashMap<String, String>)> =
                Vec::new();
            for (c_idx, c) in children.iter().enumerate() {
                if !is_non_empty_visual_element(c, ctx.base, ctx.deferred_images) {
                    continue;
                }
                if let HtmlDomNode::Element {
                    tag: ctag,
                    attrs: cattrs,
                    children: cchildren,
                } = c
                {
                    if is_skip_to_content_anchor(ctag, cattrs, cchildren) {
                        continue;
                    }
                    let cinfo = build_elem_match_info(ctag, cattrs, c_idx, children.len(), &[]);
                    let cinline = cattrs
                        .iter()
                        .find(|(k, _)| k == "style")
                        .map(|(_, v)| v.as_str());
                    let ccss = ctx
                        .css_sheet
                        .compute_style(&cinfo, &child_ancestors, cinline);
                    if is_css_visually_hidden(&ccss) {
                        continue;
                    }
                    visible_children_with_css.push((c, ccss));
                }
            }
            let visible_elem_children: Vec<&HtmlDomNode> = visible_children_with_css
                .iter()
                .map(|(c, _)| *c)
                .collect();

            // Rescue CSS image-replacement brand logos (`<a><span class="site-logo">...</span></a>`)
            // AND pure image-only links (`<a href="..." aria-label="programme image"><div class="teaser__image"><img ...></div></a>`)!
            if sml_kind == "link" {
                let link_href = sml_attrs.get("href").cloned().unwrap_or_default();
                let link_plain = collect_plain_text(children, false);

                // (a) CSS background-image logo on `<a>` itself or its single child (`<span class="site-logo">`)
                let mut logo_bg_spec: Option<(String, Option<f32>, Option<f32>)> = None;
                let self_is_img_replace = classes.iter().any(|c| c.contains("logo"))
                    || matched_css
                        .get("text-indent")
                        .and_then(|t| parse_css_px(t, 16.0_f32, 400.0_f32))
                        .map(|px| px <= -40.0_f32)
                        .unwrap_or(false)
                    || matched_css
                        .get("font-size")
                        .and_then(|fs| parse_css_px(fs, 16.0_f32, 16.0_f32))
                        .map(|px| px <= 1.0_f32)
                        .unwrap_or(false);
                if self_is_img_replace {
                    if let Some(bg_u) = &css_bg_image {
                        let lw = matched_css
                            .get("width")
                            .and_then(|v| parse_explicit_non_pct_px(v));
                        let lh = matched_css
                            .get("height")
                            .and_then(|v| parse_explicit_non_pct_px(v));
                        logo_bg_spec = Some((bg_u.clone(), lw, lh));
                    }
                }
                if logo_bg_spec.is_none() && visible_children_with_css.len() == 1 {
                    let (only_c, only_ccss) = &visible_children_with_css[0];
                    if let HtmlDomNode::Element { attrs: cattrs, .. } = only_c {
                        let child_has_logo = cattrs.iter().any(|(k, v)| {
                            k == "class" && v.to_ascii_lowercase().contains("logo")
                        }) || only_ccss
                            .get("text-indent")
                            .and_then(|t| parse_css_px(t, 16.0_f32, 400.0_f32))
                            .map(|px| px <= -40.0_f32)
                            .unwrap_or(false)
                            || only_ccss
                                .get("font-size")
                                .and_then(|fs| parse_css_px(fs, 16.0_f32, 16.0_f32))
                                .map(|px| px <= 1.0_f32)
                                .unwrap_or(false);
                        if child_has_logo {
                            let c_bg_u = ["background-image", "background"]
                                .iter()
                                .find_map(|p| only_ccss.get(*p))
                                .and_then(|v| extract_css_url(v))
                                .and_then(|u| normalize_and_recode_image_src(&u, ctx.base));
                            if let Some(norm_u) = c_bg_u {
                                let lw = only_ccss
                                    .get("width")
                                    .and_then(|v| parse_explicit_non_pct_px(v));
                                let lh = only_ccss
                                    .get("height")
                                    .and_then(|v| parse_explicit_non_pct_px(v));
                                logo_bg_spec = Some((norm_u, lw, lh));
                            }
                        }
                    }
                }
                if let Some((logo_src, lw, lh)) = logo_bg_spec {
                    ctx.emitted_img_srcs.insert(logo_src.clone());
                    let alt_lbl = if !link_plain.is_empty() {
                        link_plain
                    } else {
                        sml_attrs
                            .get("alt")
                            .cloned()
                            .unwrap_or_else(|| "Logo".to_string())
                    };
                    out.push_str(&format!(
                        "{}image (src: \"{}\", alt: \"{}\"",
                        pad,
                        escape_sml_string(&logo_src),
                        escape_sml_string(&alt_lbl)
                    ));
                    if !link_href.is_empty() {
                        out.push_str(&format!(", href: \"{}\"", escape_sml_string(&link_href)));
                    }
                    if let Some(w_px) = lw.filter(|v| *v >= 16.0_f32) {
                        out.push_str(&format!(", width: \"{:.0}\"", w_px.min(280.0_f32)));
                    }
                    if let Some(h_px) = lh.filter(|v| *v >= 14.0_f32) {
                        out.push_str(&format!(", height: \"{:.0}\"", h_px.min(96.0_f32)));
                    }
                    if let Some(sp) = sml_attrs.get("span") {
                        out.push_str(&format!(", span: \"{}\"", escape_sml_string(sp)));
                    }
                    out.push_str(")\n");
                    return;
                }

                // (b) Pure image-only link (`<a href="..." aria-label="..."><div class="teaser__image"><img src="..."></div></a>`)
                if link_plain.is_empty() && visible_elem_children.len() == 1 {
                    if let Some((img_src, img_alt, exp_w, exp_h)) = extract_single_wrapped_img(
                        visible_elem_children[0],
                        ctx.base,
                        ctx.deferred_images,
                    ) {
                        ctx.emitted_img_srcs.insert(img_src.clone());
                        let eff_alt = img_alt
                            .filter(|s| !s.trim().is_empty())
                            .or_else(|| sml_attrs.get("alt").cloned())
                            .unwrap_or_default();
                        let in_header_bar = ancestors.iter().any(|a| a.tag == "header");
                        out.push_str(&format!(
                            "{}image (src: \"{}\"",
                            pad,
                            escape_sml_string(&img_src)
                        ));
                        if !eff_alt.is_empty() {
                            out.push_str(&format!(", alt: \"{}\"", escape_sml_string(&eff_alt)));
                        }
                        if !link_href.is_empty() {
                            out.push_str(&format!(", href: \"{}\"", escape_sml_string(&link_href)));
                        }
                        if let Some(w_val) = exp_w {
                            out.push_str(&format!(", width: \"{}\"", escape_sml_string(&w_val)));
                            if let Some(h_val) = exp_h {
                                out.push_str(&format!(
                                    ", height: \"{}\"",
                                    escape_sml_string(&h_val)
                                ));
                            }
                        } else if !in_header_bar {
                            out.push_str(", width: \"100%\"");
                        }
                        if let Some(al) = &effective_align {
                            out.push_str(&format!(", align: \"{}\"", escape_sml_string(al)));
                        }
                        if let Some(sp) = sml_attrs.get("span") {
                            out.push_str(&format!(", span: \"{}\"", escape_sml_string(sp)));
                        }
                        out.push_str(")\n");
                        return;
                    }
                }
            }

            // 1. Detect horizontal utility/toolbar link & button bars (e.g. Google's top header, submit button row, footer strips)
            if matches!(sml_kind, "div" | "footer" | "header" | "section")
                && css_bg_image.is_none()
            {
                let parent_sb = matched_css
                    .get("justify-content")
                    .map(|j| j.to_ascii_lowercase().contains("between"))
                    .unwrap_or(false);
                let mut bar_items = Vec::new();
                let mut inner_bar_align: Option<String> = None;
                let bar_ok = collect_horizontal_bar_items(
                    children,
                    &child_ancestors,
                    parent_sb,
                    ctx,
                    &mut inner_bar_align,
                    &mut bar_items,
                );
                // Trim leading/trailing spacers
                while matches!(bar_items.first(), Some(HorizontalBarItem::Spacer)) {
                    bar_items.remove(0);
                }
                while matches!(bar_items.last(), Some(HorizontalBarItem::Spacer)) {
                    bar_items.pop();
                }
                let leaf_count = bar_items
                    .iter()
                    .filter(|it| matches!(it, HorizontalBarItem::Node(_, _)))
                    .count();
                let has_spacer = bar_items
                    .iter()
                    .any(|it| matches!(it, HorizontalBarItem::Spacer));

                if bar_ok && (2..=20).contains(&leaf_count) {
                    let all_anchor_links = bar_items.iter().all(|it| match it {
                        HorizontalBarItem::Spacer => true,
                        HorizontalBarItem::Node(
                            HtmlDomNode::Element { tag: ltag, .. },
                            _,
                        ) => ltag == "a",
                        _ => false,
                    });
                    let row_align = if has_spacer {
                        None
                    } else if id_opt == Some("gb") {
                        Some("right".to_string())
                    } else if let Some(al) = effective_align.clone().or(inner_bar_align) {
                        Some(al)
                    } else if all_anchor_links
                        && !in_search_form
                        && (sml_kind == "header" || (indent <= 2 && sml_kind != "footer"))
                    {
                        Some("center".to_string())
                    } else {
                        None
                    };
                    let gap_px = matched_css
                        .get("column-gap")
                        .or_else(|| matched_css.get("gap"))
                        .and_then(|g| parse_css_px(g, 16.0_f32, 800.0_f32))
                        .unwrap_or_else(|| if in_search_form { 12.0_f32 } else { 16.0_f32 });
                    let mut row_hdr = format!("{}row (gap: \"{:.0}\"", pad, gap_px);
                    if let Some(al) = &row_align {
                        row_hdr.push_str(&format!(", align: \"{}\"", escape_sml_string(al)));
                    }
                    if let Some(sp) = sml_attrs.get("span") {
                        row_hdr.push_str(&format!(", span: \"{}\"", escape_sml_string(sp)));
                    }
                    if let Some(id_s) = id_opt {
                        row_hdr.push_str(&format!(", id: \"{}\"", escape_sml_string(id_s)));
                    }
                    if let Some(bg_s) = sml_attrs.get("background") {
                        if !in_search_form {
                            row_hdr
                                .push_str(&format!(", background: \"{}\"", escape_sml_string(bg_s)));
                        }
                    }
                    row_hdr.push_str(") {\n");
                    out.push_str(&row_hdr);
                    if let Some(fg) = &pushed_fg_for_children {
                        ctx.inherited_fg_stack.push(fg.clone());
                    }
                    let child_pad = "    ".repeat(indent + 1);
                    let mut b_idx = 0usize;
                    let mut prev_was_spacer = false;
                    for item in &bar_items {
                        match item {
                            HorizontalBarItem::Spacer => {
                                if !prev_was_spacer {
                                    out.push_str(&format!("{}spacer\n", child_pad));
                                    prev_was_spacer = true;
                                }
                            }
                            HorizontalBarItem::Node(leaf, leaf_ancs) => {
                                prev_was_spacer = false;
                                if let HtmlDomNode::Element {
                                    tag: ltag,
                                    attrs: lattrs,
                                    ..
                                } = leaf
                                {
                                    let linfo = build_elem_match_info(
                                        ltag,
                                        lattrs,
                                        b_idx,
                                        leaf_count,
                                        &[],
                                    );
                                    b_idx += 1;
                                    emit_sml_node(
                                        leaf,
                                        &linfo,
                                        indent + 1,
                                        ctx,
                                        leaf_ancs,
                                        None,
                                        None,
                                        out,
                                    );
                                }
                            }
                        }
                    }
                    if pushed_fg_for_children.is_some() {
                        ctx.inherited_fg_stack.pop();
                    }
                    out.push_str(&format!("{}}}\n", pad));
                    return;
                }
            }

            // 2. Detect CSS Grid, Multi-Card Flexbox, Float Columns, Semantic `[content + <aside>]`, W3.CSS `.w3-row`, Bootstrap `.row`, or Multi-Thumbnail Image Strips!
            if matches!(
                sml_kind,
                "div" | "container" | "card" | "main" | "section" | "header"
            ) && !in_search_form
                && visible_elem_children.len() >= 2
            {
                let disp = matched_css
                    .get("display")
                    .map(|d| d.trim().to_ascii_lowercase())
                    .unwrap_or_default();
                let flex_dir = matched_css
                    .get("flex-direction")
                    .map(|d| d.trim().to_ascii_lowercase())
                    .unwrap_or_default();
                let is_css_grid = disp == "grid" || disp == "inline-grid";
                let is_framework_row = classes.iter().any(|c| {
                    matches!(
                        c.as_str(),
                        "w3-row" | "w3-row-padding" | "w3-cell-row" | "row"
                    )
                });
                let is_horizontal_flex = (disp == "flex" || disp == "inline-flex")
                    && !flex_dir.starts_with("column");
                let has_block_or_media_children = visible_elem_children.iter().all(|c| {
                    if let HtmlDomNode::Element {
                        tag: ct,
                        children: cch,
                        ..
                    } = c
                    {
                        if matches!(
                            ct.as_str(),
                            "div"
                                | "section"
                                | "article"
                                | "aside"
                                | "figure"
                                | "img"
                                | "picture"
                                | "header"
                                | "footer"
                                | "nav"
                                | "main"
                                | "svg"
                                | "h1"
                                | "h2"
                                | "h3"
                        ) {
                            true
                        } else if ct == "a" {
                            // Only treat `<a>` as a grid card item if it wraps media or block elements (never plain text links!)
                            node_contains_image_descendant(c, ctx.base, ctx.deferred_images)
                                || cch.iter().any(|gc| {
                                    matches!(
                                        gc,
                                        HtmlDomNode::Element { tag: gct, .. }
                                            if matches!(gct.as_str(), "div" | "article" | "section" | "figure")
                                    )
                                })
                        } else {
                            false
                        }
                    } else {
                        false
                    }
                });
                let float_count = visible_children_with_css
                    .iter()
                    .filter(|(_, ccss)| {
                        ccss.get("float")
                            .map(|f| {
                                let fl = f.trim().to_ascii_lowercase();
                                fl == "left" || fl == "right"
                            })
                            .unwrap_or(false)
                    })
                    .count();
                let is_float_columns = float_count >= 2 && has_block_or_media_children;
                let abs_sidebar_info: Option<(usize, bool)> = if visible_children_with_css.len() >= 3 && has_block_or_media_children {
                    visible_children_with_css
                        .iter()
                        .enumerate()
                        .skip(1)
                        .find_map(|(i, (cn, ccss))| {
                            let is_aside = match cn {
                                HtmlDomNode::Element { tag: t, attrs: a, .. } => {
                                    t == "aside"
                                        || a.iter().any(|(k, v)| {
                                            k == "class" && v.to_ascii_lowercase().contains("sidebar")
                                        })
                                }
                                _ => false,
                            };
                            let is_abs = ccss
                                .get("position")
                                .map(|p| {
                                    let pl = p.trim().to_ascii_lowercase();
                                    pl == "absolute"
                                        || pl == "fixed"
                                        || (pl == "relative"
                                            && ccss.get("left").is_some()
                                            && ccss.get("width").is_some())
                                })
                                .unwrap_or(false);
                            let parent_w = matched_css
                                .get("width")
                                .and_then(|v| parse_css_px(v, 16.0_f32, 1200.0_f32));
                            let main_narrow_w = visible_children_with_css[0]
                                .1
                                .get("width")
                                .and_then(|v| parse_css_px(v, 16.0_f32, 1200.0_f32));
                            let narrow_main_with_aside = match (parent_w, main_narrow_w) {
                                (Some(pw), Some(mw)) if pw >= 500.0 && mw > 120.0 && mw <= pw * 0.75 => true,
                                _ => false,
                            };
                            if !is_aside || (!is_abs && !narrow_main_with_aside) {
                                return None;
                            }
                            let is_right = if !is_abs && narrow_main_with_aside {
                                true
                            } else {
                                ccss.get("right").is_some()
                                    || ccss
                                        .get("margin-left")
                                        .and_then(|v| parse_css_px(v, 16.0_f32, 1000.0_f32))
                                        .map(|px| px >= 220.0_f32)
                                        .unwrap_or(false)
                                    || ccss
                                        .get("left")
                                        .and_then(|v| parse_css_px(v, 16.0_f32, 1000.0_f32))
                                        .map(|px| px >= 220.0_f32)
                                        .unwrap_or(false)
                            };
                            Some((i, is_right))
                        })
                } else {
                    None
                };
                let is_semantic_aside_layout = visible_elem_children.len() == 2
                    && has_block_or_media_children
                    && {
                        let is_aside_like = |n: &HtmlDomNode| match n {
                            HtmlDomNode::Element { tag: t, attrs: a, .. } => {
                                t == "aside"
                                    || a.iter().any(|(k, v)| {
                                        k == "class"
                                            && v.split_whitespace().any(|cls| {
                                                let cl = cls.to_ascii_lowercase();
                                                cl == "sidebar" || cl == "secondary-content"
                                            })
                                    })
                            }
                            _ => false,
                        };
                        let c0_aside = is_aside_like(visible_elem_children[0]);
                        let c1_aside = is_aside_like(visible_elem_children[1]);
                        c0_aside ^ c1_aside
                    };
                let is_hero_banner_two_col = visible_elem_children.len() == 2
                    && has_block_or_media_children
                    && classes.iter().any(|c| c == "hero" || c.starts_with("hero--"))
                    && node_contains_image_descendant(
                        visible_elem_children[1],
                        ctx.base,
                        ctx.deferred_images,
                    );
                // Also auto-grid pure multi-image / linked-thumbnail strips (>= 4 image items, e.g. Google Images / search result photo strips!)
                let is_thumbnail_gallery_strip = visible_elem_children.len() >= 4
                    && visible_elem_children.iter().all(|c| {
                        node_contains_image_descendant(c, ctx.base, ctx.deferred_images)
                    });

                if is_css_grid
                    || is_framework_row
                    || (is_horizontal_flex && has_block_or_media_children)
                    || is_float_columns
                    || is_semantic_aside_layout
                    || abs_sidebar_info.is_some()
                    || is_hero_banner_two_col
                    || is_thumbnail_gallery_strip
                {
                    let explicit_tracks = matched_css
                        .get("grid-template-columns")
                        .and_then(|gtc| parse_grid_template_spans(gtc));
                    let fallback_cols = if is_thumbnail_gallery_strip
                        && !is_css_grid
                        && !is_framework_row
                    {
                        4usize
                    } else {
                        visible_elem_children.len().clamp(2, 4)
                    };
                    let default_span = (12 / fallback_cols).max(2);
                    let mut reordered_storage: Option<Vec<HtmlDomNode>> = None;
                    let tracks = if let Some((sb_idx, is_right)) = abs_sidebar_info {
                        let parent_px = matched_css
                            .get("width")
                            .or_else(|| matched_css.get("max-width"))
                            .filter(|w| !w.contains('%'))
                            .and_then(|w| parse_css_px(w, 16.0_f32, 1440.0_f32));
                        let sb_w = visible_children_with_css[sb_idx]
                            .1
                            .get("width")
                            .and_then(|w| {
                                let wt = w.trim();
                                if let Some(pct_s) = wt.strip_suffix('%') {
                                    pct_s.trim().parse::<f32>().ok().map(|pct| {
                                        ((pct / 100.0) * 12.0).round().clamp(3.0, 6.0) as usize
                                    })
                                } else if let (Some(sb_px), Some(pw)) =
                                    (parse_css_px(wt, 16.0_f32, 1200.0_f32), parent_px)
                                {
                                    if pw > 200.0 {
                                        Some(((sb_px / pw) * 12.0).round().clamp(3.0, 6.0) as usize)
                                    } else {
                                        None
                                    }
                                } else {
                                    None
                                }
                            })
                            .unwrap_or(4);
                        let main_w = 12usize.saturating_sub(sb_w).max(6);
                        let mut reordered: Vec<HtmlDomNode> = Vec::with_capacity(visible_children_with_css.len());
                        let mut tr = Vec::with_capacity(visible_children_with_css.len());
                        if is_right {
                            reordered.push(visible_children_with_css[0].0.clone());
                            reordered.push(visible_children_with_css[sb_idx].0.clone());
                            tr.push(main_w);
                            tr.push(sb_w);
                        } else {
                            reordered.push(visible_children_with_css[sb_idx].0.clone());
                            reordered.push(visible_children_with_css[0].0.clone());
                            tr.push(sb_w);
                            tr.push(main_w);
                        }
                        for (idx, (cn, _)) in visible_children_with_css.iter().enumerate().skip(1) {
                            if idx != sb_idx {
                                reordered.push((*cn).clone());
                                tr.push(12);
                            }
                        }
                        reordered_storage = Some(reordered);
                        tr
                    } else if let Some(et) = explicit_tracks {
                        if et.len() > visible_elem_children.len() && visible_elem_children.len() == 2 {
                            // E.g. 3-track named grid (`"left main icon"`) with 2 actual DOM children (`main` + `icon`)
                            let a = et[et.len() - 2];
                            let b = et[et.len() - 1];
                            let sum = (a + b).max(1);
                            let c0 = ((a as f32 / sum as f32) * 12.0_f32)
                                .round()
                                .clamp(3.0_f32, 9.0_f32) as usize;
                            vec![c0, 12 - c0]
                        } else {
                            et
                        }
                    } else if is_float_columns {
                        let fallback_float_span = (12 / float_count.clamp(2, 4)).max(3);
                        visible_children_with_css
                            .iter()
                            .map(|(_, ccss)| {
                                let is_floated = ccss
                                    .get("float")
                                    .map(|f| {
                                        let fl = f.trim().to_ascii_lowercase();
                                        fl == "left" || fl == "right"
                                    })
                                    .unwrap_or(false);
                                if !is_floated {
                                    12
                                } else if let Some(pct) = ccss
                                    .get("width")
                                    .and_then(|w| w.trim().strip_suffix('%'))
                                    .and_then(|n| n.trim().parse::<f32>().ok())
                                {
                                    ((pct / 100.0_f32) * 12.0_f32)
                                        .round()
                                        .clamp(2.0_f32, 12.0_f32) as usize
                                } else {
                                    fallback_float_span
                                }
                            })
                            .collect()
                    } else if is_semantic_aside_layout {
                        let first_is_aside = matches!(
                            visible_elem_children[0],
                            HtmlDomNode::Element { tag: t, attrs: a, .. }
                                if t == "aside"
                                    || a.iter().any(|(k, v)| k == "class" && v.to_ascii_lowercase().contains("sidebar"))
                        );
                        if first_is_aside {
                            vec![4, 8]
                        } else {
                            vec![8, 4]
                        }
                    } else if is_hero_banner_two_col {
                        vec![7, 5]
                    } else {
                        vec![default_span; fallback_cols]
                    };
                    let gap_px = matched_css
                        .get("column-gap")
                        .or_else(|| matched_css.get("gap"))
                        .and_then(|g| parse_css_px(g, 16.0_f32, 1000.0_f32))
                        .unwrap_or(16.0_f32)
                        .clamp(4.0_f32, 48.0_f32);

                    let saved_emitted = ctx.emitted_img_srcs.clone();
                    if let Some(fg) = &pushed_fg_for_children {
                        ctx.inherited_fg_stack.push(fg.clone());
                    }
                    let mut grid_body = String::new();
                    let slice_for_grid: &[HtmlDomNode] = reordered_storage
                        .as_deref()
                        .unwrap_or(children);
                    emit_sibling_slice(
                        slice_for_grid,
                        indent + 1,
                        ctx,
                        &child_ancestors,
                        effective_align.as_deref(),
                        Some(&tracks),
                        &mut grid_body,
                    );
                    if pushed_fg_for_children.is_some() {
                        ctx.inherited_fg_stack.pop();
                    }
                    let child_pad = "    ".repeat(indent + 1);
                    let emitted_grid_items = grid_body
                        .lines()
                        .filter(|line| {
                            line.starts_with(&child_pad)
                                && line[child_pad.len()..]
                                    .chars()
                                    .next()
                                    .map(|ch| !ch.is_whitespace() && ch != '}')
                                    .unwrap_or(false)
                        })
                        .count();

                    if emitted_grid_items >= 2 {
                        let grid_fixed_w = matched_css
                            .get("width")
                            .or_else(|| matched_css.get("max-width"))
                            .filter(|w| !w.contains('%'))
                            .and_then(|w| parse_css_px(w, 16.0_f32, 1440.0_f32))
                            .filter(|&px| (320.0_f32..=1440.0_f32).contains(&px));
                        let grid_is_centered = (matched_css.get("margin-left").map(|s| s.trim()) == Some("auto")
                            && matched_css.get("margin-right").map(|s| s.trim()) == Some("auto"))
                            || matched_css
                                .get("margin")
                                .map(|m| m.to_ascii_lowercase().contains("auto"))
                                .unwrap_or(false)
                            || (matched_css.get("position").map(|p| p.trim().eq_ignore_ascii_case("absolute")).unwrap_or(false)
                                && matched_css.get("left").map(|l| l.trim() == "50%").unwrap_or(false)
                                && matched_css.get("margin-left").map(|ml| ml.trim().starts_with('-')).unwrap_or(false));

                        let mut grid_hdr =
                            format!("{}grid (columns: \"12\", gap: \"{:.0}\"", pad, gap_px);
                        if let Some(sp) = sml_attrs.get("span") {
                            grid_hdr.push_str(&format!(", span: \"{}\"", escape_sml_string(sp)));
                        }
                        if let Some(fw) = grid_fixed_w {
                            grid_hdr.push_str(&format!(", max_width: \"{:.0}px\"", fw));
                        }
                        if grid_is_centered && grid_fixed_w.is_some() {
                            grid_hdr.push_str(", lock_middle: \"true\", position: \"center\"");
                        }
                        if let Some(bg) = sml_attrs.get("background") {
                            grid_hdr
                                .push_str(&format!(", background: \"{}\"", escape_sml_string(bg)));
                        }
                        if let Some(pad_v) = sml_attrs.get("padding") {
                            grid_hdr
                                .push_str(&format!(", padding: \"{}\"", escape_sml_string(pad_v)));
                        }
                        if let Some(ref bg_u) = css_bg_image {
                            grid_hdr.push_str(&format!(
                                ", bg_image: \"{}\", bg_mode: \"{}\"",
                                escape_sml_string(bg_u),
                                css_bg_mode
                            ));
                        }
                        grid_hdr.push_str(") {\n");
                        out.push_str(&grid_hdr);
                        out.push_str(&grid_body);
                        out.push_str(&format!("{}}}\n", pad));
                        return;
                    } else {
                        *ctx.emitted_img_srcs = saved_emitted;
                    }
                }
            }

            // 3. Unwrap redundant unstyled single-child pass-through `<div>` wrappers,
            //    collapse single-`<nav>` wrapper `<div>`s (inheriting wrapper background onto `navbar`),
            //    and emit pure CSS `background-image` empty `<div>`s directly as `image`!
            let has_direct_text = children.iter().any(|c| match c {
                HtmlDomNode::Text(t) => !collapse_ws(t).is_empty(),
                _ => false,
            });

            if matches!(sml_kind, "h1" | "h2" | "h3" | "h4" | "h5" | "h6") {
                let ti = matched_css
                    .get("text-indent")
                    .map(|v| v.trim().to_ascii_lowercase())
                    .unwrap_or_default();
                let ov = matched_css
                    .get("overflow")
                    .map(|v| v.trim().to_ascii_lowercase())
                    .unwrap_or_default();
                let pos_v = matched_css
                    .get("position")
                    .map(|v| v.trim().to_ascii_lowercase())
                    .unwrap_or_default();
                let left_v = matched_css
                    .get("left")
                    .map(|v| v.trim().to_ascii_lowercase())
                    .unwrap_or_default();
                let w_px = matched_css
                    .get("width")
                    .and_then(|v| parse_css_px(v, 16.0_f32, 800.0_f32));
                let raw_h_px = matched_css
                    .get("height")
                    .and_then(|v| parse_css_px(v, 16.0_f32, 800.0_f32));
                let pad_top_px = matched_css
                    .get("padding-top")
                    .map(|s| s.as_str())
                    .or_else(|| {
                        matched_css
                            .get("padding")
                            .and_then(|p| p.split_whitespace().next())
                    })
                    .and_then(|v| parse_css_px(v, 16.0_f32, 800.0_f32))
                    .filter(|&p| p > 4.0_f32);
                // Phark / Leahy-Langridge image replacement (`height: 0; padding-top: 24px; overflow: hidden`)
                let eff_h_px = match raw_h_px {
                    Some(h) if h > 1.0_f32 => Some(h),
                    _ => pad_top_px.or(raw_h_px),
                };
                let is_offscreen_hidden = ti.starts_with('-')
                    || (ti.contains("100%") && ov == "hidden")
                    || (pos_v == "absolute" && left_v.starts_with('-'));
                let is_img_replaced = is_offscreen_hidden
                    || ti.contains("100%")
                    || (ov == "hidden" && w_px.is_some() && eff_h_px.is_some());
                if let Some(ref bg_url) = css_bg_image {
                    if is_img_replaced {
                        out.push_str(&format!(
                            "{}image (src: \"{}\"",
                            pad,
                            escape_sml_string(bg_url)
                        ));
                        if let Some(w) = w_px {
                            out.push_str(&format!(", width: \"{:.0}\"", w.clamp(16.0, 960.0)));
                        }
                        if let Some(h) = eff_h_px {
                            out.push_str(&format!(", height: \"{:.0}\"", h.clamp(12.0, 640.0)));
                        }
                        if let Some(sp) = sml_attrs.get("span") {
                            out.push_str(&format!(", span: \"{}\"", escape_sml_string(sp)));
                        }
                        out.push_str(")\n");
                        return;
                    }
                } else if is_offscreen_hidden {
                    // Heading hidden offscreen (parent `<header>` or `.page-wrapper` carries the graphic)
                    return;
                }
            }

            let header_children_all_offscreen = sml_kind == "header"
                && !visible_children_with_css.is_empty()
                && visible_children_with_css.iter().all(|(c, c_css)| {
                    if let HtmlDomNode::Element { tag: ct, .. } = c {
                        if !matches!(ct.as_str(), "h1" | "h2" | "h3" | "h4" | "h5" | "h6") {
                            return false;
                        }
                        let has_own_bg = c_css
                            .get("background-image")
                            .or_else(|| c_css.get("background"))
                            .and_then(|v| extract_css_url(v))
                            .is_some();
                        if has_own_bg {
                            return false;
                        }
                        let ti = c_css.get("text-indent").map(|v| v.trim().to_ascii_lowercase()).unwrap_or_default();
                        let ov = c_css.get("overflow").map(|v| v.trim().to_ascii_lowercase()).unwrap_or_default();
                        let pos_v = c_css.get("position").map(|v| v.trim().to_ascii_lowercase()).unwrap_or_default();
                        let left_v = c_css.get("left").map(|v| v.trim().to_ascii_lowercase()).unwrap_or_default();
                        ti.starts_with('-')
                            || (ti.contains("100%") && ov == "hidden")
                            || (pos_v == "absolute" && left_v.starts_with('-'))
                    } else {
                        false
                    }
                });

            if matches!(sml_kind, "div" | "span" | "header")
                && !has_direct_text
                && (visible_elem_children.is_empty() || header_children_all_offscreen)
                && (sml_kind == "header"
                    || (!sml_attrs.contains_key("background")
                        && !sml_attrs.contains_key("border_width")))
            {
                if let Some(bg_url) = css_bg_image {
                    let w_px = matched_css
                        .get("width")
                        .and_then(|v| parse_css_px(v, 16.0_f32, 960.0_f32));
                    let h_px = matched_css
                        .get("height")
                        .and_then(|v| parse_css_px(v, 16.0_f32, 960.0_f32));
                    out.push_str(&format!(
                        "{}image (src: \"{}\"",
                        pad,
                        escape_sml_string(&bg_url)
                    ));
                    if let Some(w) = w_px {
                        out.push_str(&format!(", width: \"{:.0}\"", w.clamp(24.0, 1200.0)));
                    } else {
                        out.push_str(", width: \"100%\"");
                    }
                    if let Some(h) = h_px {
                        out.push_str(&format!(", height: \"{:.0}\"", h.clamp(16.0, 960.0)));
                    }
                    if let Some(sp) = sml_attrs.get("span") {
                        out.push_str(&format!(", span: \"{}\"", escape_sml_string(sp)));
                    }
                    out.push_str(")\n");
                    return;
                } else if sml_kind == "header" {
                    let reserve_h = matched_css
                        .get("margin-top")
                        .or_else(|| matched_css.get("height"))
                        .and_then(|v| parse_css_px(v, 16.0_f32, 960.0_f32))
                        .unwrap_or(0.0_f32);
                    if reserve_h >= 40.0_f32 {
                        out.push_str(&format!(
                            "{}header (min_height: \"{:.0}px\") {{}}\n",
                            pad,
                            reserve_h.clamp(40.0, 640.0)
                        ));
                        return;
                    }
                }
            }

            if matches!(sml_kind, "div" | "container" | "card")
                && forced_span.is_none()
                && css_bg_image.is_none()
                && !has_direct_text
                && visible_elem_children.len() == 1
                && node_wraps_only_single_nav(
                    visible_elem_children[0],
                    ctx.base,
                    ctx.deferred_images,
                )
            {
                ctx.inherited_bg_hint = sml_attrs
                    .get("background")
                    .cloned()
                    .or(pending_bg_hint);
                emit_sibling_slice(
                    children,
                    indent,
                    ctx,
                    &child_ancestors,
                    effective_align.as_deref(),
                    None,
                    out,
                );
                ctx.inherited_bg_hint = None;
                return;
            }

            if matches!(
                sml_kind,
                "div" | "container" | "card" | "panel" | "main" | "section"
            ) && forced_span.is_none()
            {
                let box_fixed_w = matched_css
                    .get("width")
                    .or_else(|| matched_css.get("max-width"))
                    .filter(|w| !w.contains('%'))
                    .and_then(|w| parse_css_px(w, 16.0_f32, 1440.0_f32))
                    .filter(|&px| (320.0_f32..=1440.0_f32).contains(&px));
                let box_is_centered = (matched_css.get("margin-left").map(|s| s.trim())
                    == Some("auto")
                    && matched_css.get("margin-right").map(|s| s.trim()) == Some("auto"))
                    || matched_css
                        .get("margin")
                        .map(|m| m.to_ascii_lowercase().contains("auto"))
                        .unwrap_or(false)
                    || (matched_css
                        .get("position")
                        .map(|p| p.trim().eq_ignore_ascii_case("absolute"))
                        .unwrap_or(false)
                        && matched_css.get("left").map(|l| l.trim() == "50%").unwrap_or(false)
                        && matched_css
                            .get("margin-left")
                            .map(|ml| ml.trim().starts_with('-'))
                            .unwrap_or(false));
                if let Some(fw) = box_fixed_w {
                    if !sml_attrs.contains_key("max_width") {
                        set_ordered_attr(
                            &mut sml_attrs,
                            &mut sml_attr_order,
                            "max_width",
                            format!("{:.0}px", fw),
                        );
                    }
                    if box_is_centered {
                        set_ordered_attr(
                            &mut sml_attrs,
                            &mut sml_attr_order,
                            "lock_middle",
                            "true".to_string(),
                        );
                        set_ordered_attr(
                            &mut sml_attrs,
                            &mut sml_attr_order,
                            "position",
                            "center".to_string(),
                        );
                    }
                }
            }

            let has_visual_box_styling = sml_attrs.contains_key("background")
                || sml_attrs.contains_key("border_width")
                || sml_attrs.contains_key("border_left_width")
                || sml_attrs.contains_key("shadow")
                || forced_span.is_some()
                || css_bg_image.is_some();

            if sml_kind == "div" && (!has_visual_box_styling || in_search_form) {
                if !has_direct_text && visible_elem_children.len() <= 1 {
                    emit_sibling_slice(
                        children,
                        indent,
                        ctx,
                        &child_ancestors,
                        effective_align.as_deref(),
                        None,
                        out,
                    );
                    return;
                }
            } else if matches!(
                sml_kind,
                "span" | "inline" | "strong" | "em" | "b" | "i" | "u" | "small" | "font"
            ) && !has_visual_box_styling
                && !has_direct_text
                && visible_elem_children.is_empty()
            {
                return;
            }

            if let Some(al) = &effective_align {
                if matches!(
                    sml_kind,
                    "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "p" | "form" | "table" | "row"
                        | "div" | "td" | "th" | "image" | "input" | "button" | "svg"
                ) && !sml_attrs.contains_key("align")
                {
                    sml_attr_order.push("align".to_string());
                    sml_attrs.insert("align".to_string(), al.clone());
                }
            }

            if matches!(sml_kind, "divider" | "br") {
                out.push_str(&format!("{}{}\n", pad, sml_kind));
                return;
            }

            let is_preformatted = sml_kind == "pre";
            let only_text_children = children
                .iter()
                .all(|c| matches!(c, HtmlDomNode::Text(_)));
            let only_inline_fmt = contains_only_inline_text_or_tiny_icon(children);

            let inline_text = if only_text_children
                || (only_inline_fmt
                    && matches!(
                        sml_kind,
                        "p" | "blockquote"
                            | "figcaption"
                            | "li"
                            | "dd"
                            | "td"
                            | "th"
                            | "h1"
                            | "h2"
                            | "h3"
                            | "h4"
                            | "h5"
                            | "h6"
                    ))
            {
                Some(collect_plain_text(children, is_preformatted))
            } else {
                None
            };

            let use_title_slot = matches!(
                sml_kind,
                "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "link" | "button" | "summary"
                    | "legend" | "caption" | "option" | "dt" | "th" | "label"
            );

            let mut node_title = title_override;
            let mut body_already_in_title = false;
            if sml_kind == "button" {
                if node_title.is_none() {
                    let extracted = collect_plain_text(children, false);
                    if !extracted.is_empty() {
                        node_title = Some(extracted);
                    } else if let Some(lbl) = sml_attrs
                        .get("alt")
                        .or_else(|| sml_attrs.get("value"))
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                    {
                        node_title = Some(lbl);
                    }
                }
                if node_title.is_some() {
                    body_already_in_title = true;
                } else if !sml_attrs.contains_key("href") {
                    let is_explicit_submit = sml_attrs
                        .get("type")
                        .map(|t| t.eq_ignore_ascii_case("submit"))
                        .unwrap_or(false);
                    if is_explicit_submit {
                        node_title = Some("Submit".to_string());
                        body_already_in_title = true;
                    } else {
                        return;
                    }
                }
            } else if use_title_slot && node_title.is_none() {
                let extracted = collect_plain_text(children, false);
                if !extracted.is_empty() && (only_text_children || only_inline_fmt) {
                    node_title = Some(extracted);
                    body_already_in_title = true;
                }
            }

            let bottom_bg_img_for_child = if css_bg_image.is_some()
                && matched_css
                    .get("background-repeat")
                    .map(|r| r.trim().eq_ignore_ascii_case("no-repeat"))
                    .unwrap_or(false)
                && matched_css
                    .get("background-position")
                    .map(|p| p.to_ascii_lowercase().contains("bottom"))
                    .unwrap_or(false)
                && matched_css
                    .get("padding-bottom")
                    .and_then(|pb| parse_css_px(pb, 16.0_f32, 800.0_f32))
                    .map(|pb| pb >= 120.0_f32)
                    .unwrap_or(false)
            {
                css_bg_image.clone()
            } else {
                None
            };

            let top_bg_img_above = if bottom_bg_img_for_child.is_none()
                && matches!(sml_kind, "p" | "div" | "section" | "article")
                && matches!(css_bg_mode, "top-left" | "top-center" | "top-right" | "no-repeat")
                && matched_css
                    .get("padding-top")
                    .and_then(|pt| parse_css_px(pt, 16.0_f32, 800.0_f32))
                    .map(|pt| pt >= 18.0_f32)
                    .unwrap_or(false)
            {
                css_bg_image.clone()
            } else {
                None
            };

            if let Some(ref top_url) = top_bg_img_above {
                out.push_str(&format!(
                    "{}image (src: \"{}\")\n",
                    pad,
                    escape_sml_string(top_url)
                ));
            } else if !has_direct_text && visible_elem_children.is_empty() && matches!(sml_kind, "div" | "span") && !sml_attrs.contains_key("background") && !sml_attrs.contains_key("border_width") {
                // Handled below by empty-div background-image -> image emission
            } else if bottom_bg_img_for_child.is_none() {
                if let Some(ref bg_url) = css_bg_image {
                    set_ordered_attr(
                        &mut sml_attrs,
                        &mut sml_attr_order,
                        "bg_image",
                        bg_url.clone(),
                    );
                    set_ordered_attr(
                        &mut sml_attrs,
                        &mut sml_attr_order,
                        "bg_mode",
                        css_bg_mode.to_string(),
                    );
                }
            }

            let is_bg_heading = matches!(sml_kind, "h1" | "h2" | "h3" | "h4" | "h5" | "h6")
                && sml_attrs
                    .get("background")
                    .map(|b| !b.eq_ignore_ascii_case("transparent"))
                    .unwrap_or(false)
                && (children.is_empty() || body_already_in_title);
            if is_bg_heading {
                let bg_val = sml_attrs.get("background").cloned().unwrap_or_default();
                let pad_val = sml_attrs
                    .get("padding")
                    .cloned()
                    .unwrap_or_else(|| "8px 16px".to_string());
                let mut card_line = format!(
                    "{}card (background: \"{}\", border_width: \"0\", radius: \"0px\", padding: \"{}\"",
                    pad,
                    escape_sml_string(&bg_val),
                    escape_sml_string(&pad_val)
                );
                if let Some(sp) = sml_attrs.get("span") {
                    card_line.push_str(&format!(", span: \"{}\"", escape_sml_string(sp)));
                }
                card_line.push_str(") {\n");
                out.push_str(&card_line);
                out.push_str(&format!("{}    {}", pad, sml_kind));
                if let Some(t) = &node_title {
                    out.push_str(&format!(" \"{}\"", escape_sml_string(t)));
                }
                let inner_keys: Vec<&String> = sml_attr_order
                    .iter()
                    .filter(|k| matches!(k.as_str(), "color" | "size" | "align" | "font"))
                    .collect();
                if !inner_keys.is_empty() {
                    out.push_str(" (");
                    for (i, ak) in inner_keys.iter().enumerate() {
                        if let Some(av) = sml_attrs.get(*ak) {
                            if i > 0 {
                                out.push_str(", ");
                            }
                            out.push_str(&format!("{}: \"{}\"", ak, escape_sml_string(av)));
                        }
                    }
                    out.push(')');
                }
                out.push('\n');
                out.push_str(&format!("{}}}\n", pad));
                return;
            }

            out.push_str(&pad);
            out.push_str(sml_kind);

            if let Some(t) = &node_title {
                out.push_str(&format!(" \"{}\"", escape_sml_string(t)));
            }

            if !sml_attr_order.is_empty() {
                out.push_str(" (");
                for (i, ak) in sml_attr_order.iter().enumerate() {
                    if let Some(av) = sml_attrs.get(ak) {
                        if i > 0 {
                            out.push_str(", ");
                        }
                        out.push_str(&format!("{}: \"{}\"", ak, escape_sml_string(av)));
                    }
                }
                out.push(')');
            }

            if children.is_empty() || body_already_in_title {
                out.push('\n');
            } else if let Some(txt) = &inline_text {
                if txt.is_empty() {
                    out.push('\n');
                } else {
                    out.push_str(" {\n");
                    out.push_str(&format!(
                        "{}    \"{}\"\n",
                        pad,
                        escape_sml_string(txt)
                    ));
                    out.push_str(&format!("{}}}\n", pad));
                }
            } else {
                out.push_str(" {\n");
                if let Some(fg) = &pushed_fg_for_children {
                    ctx.inherited_fg_stack.push(fg.clone());
                }
                emit_sibling_slice(
                    children,
                    indent + 1,
                    ctx,
                    &child_ancestors,
                    effective_align.as_deref(),
                    None,
                    out,
                );
                if pushed_fg_for_children.is_some() {
                    ctx.inherited_fg_stack.pop();
                }
                if let Some(ref bot_img) = bottom_bg_img_for_child {
                    out.push_str(&format!(
                        "{}    image (src: \"{}\", width: \"100%\")\n",
                        pad,
                        escape_sml_string(bot_img)
                    ));
                }
                out.push_str(&format!("{}}}\n", pad));
            }
        }
    }
}

fn extract_single_wrapped_img(
    node: &HtmlDomNode,
    base: Option<&Url>,
    deferred: &HashMap<String, String>,
) -> Option<(String, Option<String>, Option<String>, Option<String>)> {
    match node {
        HtmlDomNode::Element {
            tag,
            attrs,
            children,
        } => {
            if is_non_rendered_html_element(tag, attrs) {
                return None;
            }
            if tag == "img" || tag == "picture" {
                let src = extract_best_image_src(attrs, children, base, deferred)?;
                let child_img_attrs = children.iter().find_map(|c| match c {
                    HtmlDomNode::Element {
                        tag: ct,
                        attrs: ca,
                        ..
                    } if ct == "img" => Some(ca.as_slice()),
                    _ => None,
                });
                let alt = attrs
                    .iter()
                    .find(|(k, _)| k == "alt" || k == "title")
                    .map(|(_, v)| v.clone())
                    .or_else(|| {
                        child_img_attrs.and_then(|ca| {
                            ca.iter()
                                .find(|(k, _)| k == "alt" || k == "title")
                                .map(|(_, v)| v.clone())
                        })
                    });
                let find_dim = |dim: &str| -> Option<String> {
                    attrs
                        .iter()
                        .find(|(k, _)| k == dim)
                        .map(|(_, v)| v.trim().to_string())
                        .or_else(|| {
                            child_img_attrs.and_then(|ca| {
                                ca.iter()
                                    .find(|(k, _)| k == dim)
                                    .map(|(_, v)| v.trim().to_string())
                            })
                        })
                        .filter(|s| !s.is_empty() && s != "0" && s != "1")
                };
                return Some((src, alt, find_dim("width"), find_dim("height")));
            }
            if matches!(tag.as_str(), "div" | "span" | "figure") {
                let has_txt = children.iter().any(|c| match c {
                    HtmlDomNode::Text(t) => !collapse_ws(t).is_empty(),
                    _ => false,
                });
                if has_txt {
                    return None;
                }
                let vis_elems: Vec<&HtmlDomNode> = children
                    .iter()
                    .filter(|c| is_non_empty_visual_element(c, base, deferred))
                    .collect();
                if vis_elems.len() == 1 {
                    return extract_single_wrapped_img(vis_elems[0], base, deferred);
                }
            }
            None
        }
        HtmlDomNode::Text(_) => None,
    }
}

fn node_wraps_only_single_nav(
    node: &HtmlDomNode,
    base: Option<&Url>,
    deferred: &HashMap<String, String>,
) -> bool {
    match node {
        HtmlDomNode::Element {
            tag,
            attrs,
            children,
        } => {
            if is_non_rendered_html_element(tag, attrs) {
                return false;
            }
            if tag == "nav" {
                return true;
            }
            if tag == "div" {
                let has_txt = children.iter().any(|c| match c {
                    HtmlDomNode::Text(t) => !collapse_ws(t).is_empty(),
                    _ => false,
                });
                if has_txt {
                    return false;
                }
                let vis: Vec<&HtmlDomNode> = children
                    .iter()
                    .filter(|c| is_non_empty_visual_element(c, base, deferred))
                    .collect();
                if vis.len() == 1 {
                    return node_wraps_only_single_nav(vis[0], base, deferred);
                }
            }
            false
        }
        HtmlDomNode::Text(_) => false,
    }
}

fn compute_css_bg_mode(css: &HashMap<String, String>) -> &'static str {
    let size_v = css
        .get("background-size")
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    let rep_v = css
        .get("background-repeat")
        .or_else(|| css.get("background"))
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    let pos_v = css
        .get("background-position")
        .or_else(|| css.get("background"))
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();

    let has_bottom = pos_v.contains("bottom") || pos_v.contains("100%");
    let has_right = pos_v.contains("right");
    let has_left = pos_v.contains("left");
    let has_center = pos_v.contains("center") || pos_v.contains("50%");
    let has_top = pos_v.contains("top");

    if size_v.contains("cover") {
        "cover"
    } else if size_v.contains("100%") {
        "stretch"
    } else if rep_v.contains("repeat-x") {
        if has_bottom && !has_top {
            "repeat-x-bottom"
        } else {
            "repeat-x"
        }
    } else if rep_v.contains("repeat-y") {
        if has_right && !has_left {
            "repeat-y-right"
        } else if has_center && !has_left {
            "repeat-y-center"
        } else {
            "repeat-y"
        }
    } else if rep_v.contains("no-repeat") {
        if has_bottom && !has_top {
            if has_right {
                "bottom-right"
            } else if has_left {
                "bottom-left"
            } else {
                "bottom-center"
            }
        } else if has_top {
            if has_right {
                "top-right"
            } else if has_center && !has_left {
                "top-center"
            } else {
                "top-left"
            }
        } else if has_right && !has_left {
            "top-right"
        } else if has_center && !has_left {
            "center"
        } else {
            "top-left"
        }
    } else {
        "repeat"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::image_cache::temp_media_cache_dir;
    use crate::parser::SmlParser;

    #[test]
    fn test_w3schools_html_to_sml_roundtrip_and_site_fidelity() {
        let sample_html = r#"<!DOCTYPE html>
<html>
<head>
    <title>Songs By Michael Saxon</title>
    <style>
        body { background-color: #f8f6f0; color: #1c1f24; font-family: Arial, sans-serif; }
        .card { background: #ffffff; border-radius: 10px; text-align: center; }
        .btn { background: #3b372c; color: #ffffff; padding: 8px 16px; border-radius: 6px; }
    </style>
</head>
<body>
    <header>
        <img src="/banner.jpg" alt="Songs By Michael Saxon">
    </header>
    <nav>
        <ul>
            <li class="active"><a href="/index.html">Home</a></li>
            <li><a href="/musicals.html">Musicals</a></li>
            <li><a href="/art.html">Art</a></li>
        </ul>
    </nav>
    <div class="card">
        <h1>Welcome to the sonic gallery of Michael Saxon</h1>
        <p>An independent songwriter and composer.</p>
        <span><a class="btn" href="https://example.com">Go to Site</a></span>
    </div>
</body>
</html>"#;

        assert!(looks_like_html(sample_html));
        let sml = convert_html_to_sml_with_base(sample_html, Some("https://saxon.example.com/"));
        assert!(sml.contains("mode: light"));
        assert!(sml.contains("navbar (align: \"center\""));
        assert!(sml.contains("nav_link \"Home\""));
        assert!(sml.contains("card"));
        assert!(sml.contains("https://saxon.example.com/banner.jpg"));

        // Nested `<header><nav><ul>...` and `<div class="top-bar">` link strips must ALSO stay centered!
        let header_wrapped_nav = r#"<!DOCTYPE html>
<html><body>
    <header><nav><ul>
        <li><a href="/index.html">Home</a></li>
        <li><a href="/songs.html">Songs</a></li>
        <li><a href="/musicals.html">Musicals</a></li>
        <li><a href="/albums.html">Albums</a></li>
        <li><a href="/videos.html">Videos</a></li>
        <li><a href="/art.html">Art</a></li>
        <li><a href="/contact.html">Contact</a></li>
    </ul></nav></header>
</body></html>"#;
        let sml_header_nav =
            convert_html_to_sml_with_base(header_wrapped_nav, Some("https://michaelsaxon.com/"));
        assert!(
            sml_header_nav.contains("navbar (align: \"center\""),
            "Expected centered navbar for <header><nav>, got:\n{}",
            sml_header_nav
        );

        let topbar_div_html = r#"<!DOCTYPE html>
<html><body>
    <div class="top-bar">
        <a href="/index.html">Home</a>
        <a href="/songs.html">Songs</a>
        <a href="/musicals.html">Musicals</a>
        <a href="/contact.html">Contact</a>
    </div>
</body></html>"#;
        let sml_topbar =
            convert_html_to_sml_with_base(topbar_div_html, Some("https://michaelsaxon.com/"));
        assert!(
            sml_topbar.contains("align: \"center\""),
            "Expected centered top-bar links, got:\n{}",
            sml_topbar
        );

        let mut parser = SmlParser::new(&sml);
        let ast = parser.parse_document();
        assert!(
            ast.is_ok(),
            "Converted SML failed to parse: {:?}\n--- SML ---\n{}",
            ast.err(),
            sml
        );
    }

    #[test]
    fn test_google_style_homepage_conversion_and_clean_layout() {
        let google_like_html = r##"<!doctype html>
<html itemscope="" itemtype="http://schema.org/WebPage" lang="en-GB">
<head>
    <title>Google</title>
    <style>
        body, td, a, p, .h { font-family: arial, sans-serif }
        body { margin: 0; background: #fff; color: #202124 }
        a:link { color: #1a0dab }
        a:visited { color: #681da8 }
        a:active { color: #ea4335 }
    </style>
</head>
<body bgcolor="#fff">
    <div id="gb">
        <div>
            <div>
                <a class="gb_Z" href="https://mail.google.com/mail/">Gmail</a>
                <a class="gb_Z" href="https://www.google.com/imghp">Images</a>
                <a class="gb_d" aria-label="Google apps" href="https://www.google.co.uk/intl/en/about/products">
                    <svg class="gb_h" focusable="false" viewBox="0 0 24 24"><path d="M6,8c1.1,0 2,-0.9 2,-2s-0.9,-2 -2,-2 -2,0.9 -2,2 0.9,2 2,2zM12,20c1.1,0 2,-0.9 2,-2s-0.9,-2 -2,-2 -2,0.9 -2,2 0.9,2 2,2z"></path></svg>
                </a>
                <a class="gb_Ta" href="https://accounts.google.com/ServiceLogin"><span>Sign in</span></a>
            </div>
        </div>
    </div>
    <center>
        <div id="lga">
            <img alt="Google" height="92" src="/images/branding/googlelogo/1x/googlelogo_white_background_color_272x92dp.png" width="272" id="hplogo">
        </div>
        <form action="/search" name="f">
            <table cellpadding="0" cellspacing="0">
                <tr valign="top">
                    <td width="25%">&nbsp;</td>
                    <td align="center" nowrap="">
                        <input value="en-GB" name="hl" type="hidden">
                        <input name="source" type="hidden" value="hp">
                        <div class="ds"><input name="q" size="57" title="Google Search" value=""></div>
                        <br>
                        <span class="ds"><span class="lsbb"><input value="Google Search" name="btnG" type="submit"></span></span>
                        <span class="ds"><span class="lsbb"><input value="I'm Feeling Lucky" name="btnI" type="submit"></span></span>
                    </td>
                    <td class="fl sblc" align="left" nowrap="" width="25%">
                        <a href="/advanced_search?hl=en-GB">Advanced search</a>
                    </td>
                </tr>
            </table>
        </form>
    </center>
</body>
</html>"##;

        let sml = convert_html_to_sml_with_base(google_like_html, Some("https://www.google.com/"));

        assert!(
            !sml.contains("#681da8"),
            "Visited link selector leaked into converted SML:\n{}",
            sml
        );
        assert!(
            sml.contains("row (gap: \"16\", align: \"right\"") || sml.contains("align: \"right\""),
            "Expected right-aligned top bar row:\n{}",
            sml
        );
        assert!(
            sml.contains("icon: \"apps\""),
            "Expected 9-dot apps icon hint on <svg>:\n{}",
            sml
        );
        assert!(
            sml.contains("link \"Sign in\"") && sml.contains("variant: \"button\""),
            "Expected Sign in link with nested <span> extracted as button link:\n{}",
            sml
        );
        assert!(sml.contains("hl: \"en-GB\""));
        assert!(
            sml.contains("alt: \"Google\"") && sml.contains("align: \"center\""),
            "Expected centered Google logo image:\n{}",
            sml
        );

        let mut parser = SmlParser::new(&sml);
        let ast = parser.parse_document();
        assert!(
            ast.is_ok(),
            "Google-like SML failed to parse: {:?}\n--- SML ---\n{}",
            ast.err(),
            sml
        );
    }

    #[test]
    fn test_google_search_deferred_images_and_temp_folder_recoding() {
        // Generate a real 12x12 emerald PNG in memory and encode as base64 with `\x3d` JS escape
        let mut rgba = vec![0u8; 12 * 12 * 4];
        for px in rgba.chunks_exact_mut(4) {
            px[0] = 4;
            px[1] = 170;
            px[2] = 109;
            px[3] = 255;
        }
        let mut png_bytes = Vec::new();
        {
            use image::ImageEncoder as _;
            let enc = image::codecs::png::PngEncoder::new(&mut png_bytes);
            enc.write_image(&rgba, 12, 12, image::ExtendedColorType::Rgba8)
                .unwrap();
        }
        let b64 = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, &png_bytes)
            .replace('=', "\\x3d");

        let search_html = format!(
            r#"<!doctype html>
<html>
<head><title>cats - Google Search</title></head>
<body>
    <div style="display:flex; gap:12px;">
        <a href="https://example.com/1">
            <img id="dimg_1" src="data:image/gif;base64,R0lGODlhAQABAIAAAP///////yH5BAEKAAEALAAAAAABAAEAAAICTAEAOw==" alt="Cat One">
        </a>
        <a href="https://example.com/2">
            <img src="data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='48' height='48' viewBox='0 0 48 48'%3E%3Ccircle cx='24' cy='24' r='18' fill='%23ff6600'/%3E%3C/svg%3E" alt="Orange Vector">
        </a>
        <div>
            <noscript><img src="https://encrypted-tbn0.gstatic.com/images?q=tbn:ANd9GcTest3" alt="Noscript Cat"></noscript>
        </div>
    </div>
    <script>
        (function(){{var s='data:image/png;base64,{}';var ii=['dimg_1'];_setImagesSrc(ii,s);}})();
    </script>
</body>
</html>"#,
            b64
        );

        let sml = convert_html_to_sml_with_base(&search_html, Some("https://www.google.com/search?q=cats"));
        let cache_dir_str = temp_media_cache_dir().display().to_string();

        // 1. Both inline/deferred data URIs must be recoded into real `.png` files in temp_media_cache_dir!
        assert!(
            !sml.contains("data:image/"),
            "Raw data:image URI should have been recoded to temp file path:\n{}",
            sml
        );
        assert!(
            sml.contains(&cache_dir_str),
            "Expected temp_media_cache_dir path in SML:\n{}",
            sml
        );
        // 2. `<noscript>` fallback thumbnail must also be recovered!
        assert!(
            sml.contains("https://encrypted-tbn0.gstatic.com/images?q=tbn:ANd9GcTest3"),
            "Expected <noscript> fallback image in SML:\n{}",
            sml
        );

        let mut parser = SmlParser::new(&sml);
        let ast = parser.parse_document().expect("Search SML must parse cleanly");
        assert!(!ast.children.is_empty());
    }

    #[test]
    fn test_w3schools_css_variables_specificity_grid_and_code_bars() {
        let w3_html = r#"<!DOCTYPE html>
<html>
<head>
    <title>CSS Tutorial - W3Schools</title>
    <style>
        :root {
            --w3-green: #04AA6D;
            --panel-bg: var(--undefined-var, hsl(210, 14%, 91%));
        }
        div.box { color: crimson; }
        #featured-box { color: rebeccapurple; }
        .override-text { color: darkorange !important; }
        .db-grid {
            display: grid;
            grid-template-columns: repeat(3, 1fr);
            gap: 1.25rem;
        }
    </style>
</head>
<body>
    <div id="featured-box" class="box override-text">Specificity Winner</div>
    <div class="w3-example" style="background-color: var(--panel-bg);">
        <h3>CSS Example</h3>
        <div class="w3-code">body { background-color: lightblue; }</div>
        <a class="w3-btn w3-green" href="tryit.asp">Try it Yourself »</a>
    </div>
    <div class="db-grid">
        <div class="card"><h4>Row 1</h4></div>
        <div class="card"><h4>Row 2</h4></div>
        <div class="card"><h4>Row 3</h4></div>
    </div>
</body>
</html>"#;

        let sml = convert_html_to_sml_with_base(w3_html, Some("https://www.w3schools.com/css/default.asp"));

        // `!important` wins over `#featured-box` ID selector -> darkorange (#ff8c00)
        assert!(
            sml.contains("#ff8c00"),
            "Expected !important darkorange (#ff8c00) to win specificity:\n{}",
            sml
        );
        // `.w3-code` gets W3Schools signature 4px #04aa6d left border
        assert!(
            sml.contains("border_left_color: \"#04aa6d\""),
            "Expected W3Schools green left border on .w3-code:\n{}",
            sml
        );
        // `grid-template-columns: repeat(3, 1fr)` converts to 12-col SML grid with `span: "4"` children
        assert!(
            sml.contains("grid (columns: \"12\", gap: \"20\")") && sml.contains("span: \"4\""),
            "Expected 3-column CSS Grid mapped to span: 4 cards:\n{}",
            sml
        );

        let mut parser = SmlParser::new(&sml);
        assert!(parser.parse_document().is_ok());
    }

    #[test]
    fn test_zengarden_page5_all_18_designs() {
        let dir = std::path::Path::new("/tmp/zengarden_pg5");
        if !dir.exists() {
            return;
        }
        for id in 131..=148 {
            let html_path = dir.join(format!("{}.html", id));
            let css_path = dir.join(format!("{}.css", id));
            if !html_path.exists() || !css_path.exists() {
                continue;
            }
            let html = String::from_utf8_lossy(&std::fs::read(&html_path).expect("read html")).into_owned();
            let css = String::from_utf8_lossy(&std::fs::read(&css_path).expect("read css")).into_owned();
            let base = format!("https://csszengarden.com/{}/", id);
            let combined = html.replace("</head>", &format!("<style>\n{}\n</style></head>", css));
            let t0 = std::time::Instant::now();
            let sml = convert_html_to_sml_with_base(&combined, Some(&base));
            let ms = t0.elapsed().as_millis();

            let mut parser = SmlParser::new(&sml);
            let ast = parser.parse_document().unwrap_or_else(|e| {
                panic!("Design #{} failed SML parse: {}\n{}", id, e, &sml[..sml.len().min(1200)]);
            });

            let has_grid = sml.contains("grid (columns: \"12\"");
            let img_count = sml.matches("image (src:").count();
            let bg_img_count = sml.matches("bg_image:").count();
            let has_theme_bg = sml.lines().any(|l| l.trim_start().starts_with("background:"));
            let theme_bg_img = sml
                .lines()
                .find(|l| l.trim_start().starts_with("bg_image:"))
                .map(|l| l.trim().to_string())
                .unwrap_or_default();
            let theme_bg_mode = sml
                .lines()
                .find(|l| l.trim_start().starts_with("bg_mode:"))
                .map(|l| l.trim().to_string())
                .unwrap_or_default();
            let has_h1_text = sml.contains("CSS Zen Garden");
            let has_road = sml.contains("The Road to Enlightenment");
            let css_url_count = css.matches("url(").count();
            println!(
                "#{}: {:3}ms | len={:5} | nodes={:2} | grid={} | imgs={:2} bg_imgs={:2} (css_urls={:2}) | h1_txt={} road_txt={} | {} {}",
                id,
                ms,
                sml.len(),
                ast.children.len(),
                has_grid,
                img_count,
                bg_img_count,
                css_url_count,
                has_h1_text,
                has_road,
                theme_bg_img,
                theme_bg_mode
            );
            assert!(has_theme_bg, "Design #{} missing theme background", id);
            assert!(!ast.children.is_empty(), "Design #{} empty AST", id);
            assert!(
                !sml.contains("&rsaquo;"),
                "Design #{} left undecoded &rsaquo; entity in SML",
                id
            );
            assert!(
                !sml.contains("navbar (") && !sml.contains("navbar \""),
                "Design #{} turned sidebar <nav> into a horizontal navbar!",
                id
            );
            if id == 148 {
                assert!(
                    sml.contains("max_width: \"760px\"")
                        && sml.contains("lock_middle: \"true\"")
                        && sml.contains("position: \"center\""),
                    "Design #148 must hold middle at 760px:\n{}",
                    &sml[..sml.len().min(1200)]
                );
            }
            if id != 142 {
                // (#142 intentionally sets display:none on .preamble p:nth-child(2))
                assert!(
                    sml.contains("DOMs") && sml.contains("CSS support"),
                    "Design #{} broke inline <abbr> out of <p>!",
                    id
                );
            }
        }
    }

    #[test]
    fn test_zengarden_page7_audit_and_export_to_media() {
        let dir = std::path::Path::new("/tmp/zengarden_pg7");
        if !dir.exists() {
            return;
        }
        let ids = [
            "094", "095", "096", "097", "098", "099", "100", "101", "102", "103", "104", "105",
            "106", "107", "109", "110", "111", "112",
        ];
        let out_dir = std::path::Path::new(
            "/Users/annesaxon/.gemini/antigravity/scratch/space_browser/media/zengarden_pg7",
        );
        let _ = std::fs::create_dir_all(out_dir);

        for id in ids {
            let html_path = dir.join(format!("{}.html", id));
            let css_path = dir.join(format!("{}.css", id));
            if !html_path.exists() || !css_path.exists() {
                continue;
            }
            let html = String::from_utf8_lossy(&std::fs::read(&html_path).expect("read html")).into_owned();
            let css = String::from_utf8_lossy(&std::fs::read(&css_path).expect("read css")).into_owned();
            let base = format!("https://csszengarden.com/{}/", id);
            let combined = html.replace("</head>", &format!("<style>\n{}\n</style></head>", css));
            let t0 = std::time::Instant::now();
            let sml = convert_html_to_sml_with_base(&combined, Some(&base));
            let ms = t0.elapsed().as_millis();

            let mut parser = SmlParser::new(&sml);
            let ast = parser.parse_document().unwrap_or_else(|e| {
                panic!("Design #{} failed SML parse: {}\n{}", id, e, &sml[..sml.len().min(1200)]);
            });

            let has_grid = sml.contains("grid (columns: \"12\"");
            let has_lock_mid = sml.contains("lock_middle: \"true\"");
            let has_max_w = sml.contains("max_width:");
            let mode = if sml.contains("mode: dark") { "dark " } else { "light" };
            let img_count = sml.matches("image (src:").count();
            let bg_img_count = sml.matches("bg_image:").count();
            let css_url_count = css.matches("url(").count();
            let has_navbar = sml.contains("navbar (") || sml.contains("navbar \"");
            let has_entity = sml.contains("&rsaquo;") || sml.contains("&raquo;") || sml.contains("&mdash;");
            let abbr_ok = sml.contains("DOMs") && sml.contains("CSS support");
            let road_txt = sml.contains("The Road to Enlightenment");
            println!(
                "#{}: {:2}ms | mode={} | grid={:<5} max_w={:<5} mid={:<5} | imgs={:2} bg={:2} (urls={:2}) | nav={:<5} ent={:<5} abbr={:<5} road={:<5}",
                id, ms, mode, has_grid, has_max_w, has_lock_mid, img_count, bg_img_count, css_url_count, has_navbar, has_entity, abbr_ok, road_txt
            );

            assert!(!ast.children.is_empty(), "Design #{} empty AST", id);
            assert!(!has_navbar, "Design #{} turned sidebar <nav> into horizontal navbar!", id);
            assert!(!has_entity, "Design #{} left undecoded HTML entity!", id);

            let out_path = out_dir.join(format!("zen_{}.space", id));
            std::fs::write(&out_path, &sml).expect("write .space file");
        }

        // Write a clickable portal index page in `/media/zengarden_pg7/zen_pg7_index.space`
        let mut idx_sml = String::from(
            "space \"CSS Zen Garden — Page 7 Translated Gallery (#094–#112)\" (version: \"0.9.0\", author: \"SpaceBrowser HTML Translator\", hide_author: true) {\n\
    @theme {\n\
        mode: dark\n\
        background: #0b1020\n\
        surface: #131b30\n\
        accent: #38bdf8\n\
        text_primary: #f1f5f9\n\
        text_muted: #94a3b8\n\
        border: rgba(56, 189, 248, 0.28)\n\
    }\n\
    panel \"Translated CSS Zen Garden Page 7 Pages (18 Designs)\" (span: 12, max_width: \"900px\", lock_middle: \"true\", position: \"center\", padding: \"22px\") {\n\
        p { \"Click any translated .space page below to inspect how SpaceBrowser renders classic CSS Zen Garden layouts (#094–#112):\" }\n\
        grid (columns: \"12\", gap: \"12\") {\n",
        );
        for id in ids {
            idx_sml.push_str(&format!(
                "            card \"Zen Garden #{}\" (span: 4, padding: \"14px\") {{\n\
                row {{\n\
                    button \"Open #{}\" (href: \"zen_{}.space\")\n\
                    link \"Original Web\" (href: \"https://csszengarden.com/{}/\")\n\
                }}\n\
            }}\n",
                id, id, id, id
            ));
        }
        idx_sml.push_str("        }\n    }\n}\n");
        std::fs::write(out_dir.join("zen_pg7_index.space"), idx_sml).expect("write index .space");
    }

    #[test]
    fn test_zengarden_page8_audit_and_export_to_media() {
        let dir = std::path::Path::new("/tmp/zengarden_pg8");
        if !dir.exists() {
            return;
        }
        let ids = [
            "076", "077", "078", "079", "080", "081", "082", "083", "084", "085", "086", "087",
            "088", "089", "090", "091", "092", "093",
        ];
        let out_dir = std::path::Path::new(
            "/Users/annesaxon/.gemini/antigravity/scratch/space_browser/media/zengarden_pg8",
        );
        let _ = std::fs::create_dir_all(out_dir);

        for id in ids {
            let html_path = dir.join(format!("{}.html", id));
            let css_path = dir.join(format!("{}.css", id));
            if !html_path.exists() || !css_path.exists() {
                continue;
            }
            let html = String::from_utf8_lossy(&std::fs::read(&html_path).expect("read html")).into_owned();
            let css = String::from_utf8_lossy(&std::fs::read(&css_path).expect("read css")).into_owned();
            let base = format!("https://csszengarden.com/{}/", id);
            let combined = html.replace("</head>", &format!("<style>\n{}\n</style></head>", css));
            let t0 = std::time::Instant::now();
            let sml = convert_html_to_sml_with_base(&combined, Some(&base));
            let ms = t0.elapsed().as_millis();

            let mut parser = SmlParser::new(&sml);
            let ast = parser.parse_document().unwrap_or_else(|e| {
                panic!("Design #{} failed SML parse: {}\n{}", id, e, &sml[..sml.len().min(1200)]);
            });

            let has_grid = sml.contains("grid (columns: \"12\"");
            let has_lock_mid = sml.contains("lock_middle: \"true\"");
            let has_max_w = sml.contains("max_width:");
            let mode = if sml.contains("mode: dark") { "dark " } else { "light" };
            let img_count = sml.matches("image (src:").count();
            let bg_img_count = sml.matches("bg_image:").count();
            let anchored_bgs = sml.matches("bg_mode: \"top-").count()
                + sml.matches("bg_mode: \"bottom-").count()
                + sml.matches("bg_mode: \"center\"").count();
            let has_navbar = sml.contains("navbar (") || sml.contains("navbar \"");
            let has_entity = sml.contains("&rsaquo;") || sml.contains("&raquo;") || sml.contains("&mdash;");
            println!(
                "#{}: {:2}ms | mode={} | grid={:<5} max_w={:<5} mid={:<5} | imgs={:2} bg={:2} anchored={:2} | nav={:<5} ent={:<5}",
                id, ms, mode, has_grid, has_max_w, has_lock_mid, img_count, bg_img_count, anchored_bgs, has_navbar, has_entity
            );

            assert!(!ast.children.is_empty(), "Design #{} empty AST", id);
            assert!(!has_navbar, "Design #{} turned sidebar <nav> into horizontal navbar!", id);
            assert!(!has_entity, "Design #{} left undecoded HTML entity!", id);

            let out_path = out_dir.join(format!("zen_{}.space", id));
            std::fs::write(&out_path, &sml).expect("write .space file");
        }

        let mut idx_sml = String::from(
            "space \"CSS Zen Garden — Page 8 Translated Gallery (#076–#093)\" (version: \"0.9.0\", author: \"SpaceBrowser HTML Translator\", hide_author: true) {\n\
    @theme {\n\
        mode: dark\n\
        background: #0b1020\n\
        surface: #131b30\n\
        accent: #38bdf8\n\
        text_primary: #f1f5f9\n\
        text_muted: #94a3b8\n\
        border: rgba(56, 189, 248, 0.28)\n\
    }\n\
    panel \"Translated CSS Zen Garden Page 8 Pages (18 Designs)\" (span: 12, max_width: \"900px\", lock_middle: \"true\", position: \"center\", padding: \"22px\") {\n\
        p { \"Click any translated .space page below to inspect anchored background images & layouts (#076–#093):\" }\n\
        grid (columns: \"12\", gap: \"12\") {\n",
        );
        for id in ids {
            idx_sml.push_str(&format!(
                "            card \"Zen Garden #{}\" (span: 4, padding: \"14px\") {{\n\
                row {{\n\
                    button \"Open #{}\" (href: \"zen_{}.space\")\n\
                    link \"Original Web\" (href: \"https://csszengarden.com/{}/\")\n\
                }}\n\
            }}\n",
                id, id, id, id
            ));
        }
        idx_sml.push_str("        }\n    }\n}\n");
        std::fs::write(out_dir.join("zen_pg8_index.space"), idx_sml).expect("write index .space");
    }

    #[test]
    fn test_zengarden_page9_audit_and_export_to_media() {
        let dir = std::path::Path::new("/tmp/zengarden_pg9");
        if !dir.exists() {
            return;
        }
        let ids = [
            "058", "059", "060", "061", "062", "063", "064", "065", "066", "067", "068", "069",
            "070", "071", "072", "073", "074", "075",
        ];
        let out_dir = std::path::Path::new(
            "/Users/annesaxon/.gemini/antigravity/scratch/space_browser/media/zengarden_pg9",
        );
        let _ = std::fs::create_dir_all(out_dir);

        for id in ids {
            let html_path = dir.join(format!("{}.html", id));
            let css_path = dir.join(format!("{}.css", id));
            if !html_path.exists() || !css_path.exists() {
                continue;
            }
            let html = String::from_utf8_lossy(&std::fs::read(&html_path).expect("read html")).into_owned();
            let css = String::from_utf8_lossy(&std::fs::read(&css_path).expect("read css")).into_owned();
            let base = format!("https://csszengarden.com/{}/", id);
            let combined = html.replace("</head>", &format!("<style>\n{}\n</style></head>", css));
            let t0 = std::time::Instant::now();
            let sml = convert_html_to_sml_with_base(&combined, Some(&base));
            let ms = t0.elapsed().as_millis();

            let mut parser = SmlParser::new(&sml);
            let ast = parser.parse_document().unwrap_or_else(|e| {
                panic!("Design #{} failed SML parse: {}\n{}", id, e, &sml[..sml.len().min(1200)]);
            });

            let has_grid = sml.contains("grid (columns: \"12\"");
            let has_lock_mid = sml.contains("lock_middle: \"true\"");
            let has_max_w = sml.contains("max_width:");
            let mode = if sml.contains("mode: dark") { "dark " } else { "light" };
            let img_count = sml.matches("image (src:").count();
            let bg_img_count = sml.matches("bg_image:").count();
            let anchored_bgs = sml.matches("bg_mode: \"top-").count()
                + sml.matches("bg_mode: \"bottom-").count()
                + sml.matches("bg_mode: \"center\"").count();
            let has_navbar = sml.contains("navbar (") || sml.contains("navbar \"");
            let has_entity = sml.contains("&rsaquo;") || sml.contains("&raquo;") || sml.contains("&mdash;");
            let road_txt = sml.contains("The Road to Enlightenment");
            println!(
                "#{}: {:2}ms | mode={} | grid={:<5} max_w={:<5} mid={:<5} | imgs={:2} bg={:2} anc={:2} | road={:<5} nav={:<5} ent={:<5}",
                id, ms, mode, has_grid, has_max_w, has_lock_mid, img_count, bg_img_count, anchored_bgs, road_txt, has_navbar, has_entity
            );

            assert!(!ast.children.is_empty(), "Design #{} empty AST", id);
            assert!(!has_navbar, "Design #{} turned sidebar <nav> into horizontal navbar!", id);
            assert!(!has_entity, "Design #{} left undecoded HTML entity!", id);

            let out_path = out_dir.join(format!("zen_{}.space", id));
            std::fs::write(&out_path, &sml).expect("write .space file");
        }

        let mut idx_sml = String::from(
            "space \"CSS Zen Garden — Page 9 Translated Gallery (#058–#075)\" (version: \"0.9.0\", author: \"SpaceBrowser HTML Translator\", hide_author: true) {\n\
    @theme {\n\
        mode: dark\n\
        background: #0b1020\n\
        surface: #131b30\n\
        accent: #38bdf8\n\
        text_primary: #f1f5f9\n\
        text_muted: #94a3b8\n\
        border: rgba(56, 189, 248, 0.28)\n\
    }\n\
    panel \"Translated CSS Zen Garden Page 9 Pages (18 Designs)\" (span: 12, max_width: \"900px\", lock_middle: \"true\", position: \"center\", padding: \"22px\") {\n\
        p { \"Click any translated .space page below to inspect layouts & anchored background images (#058–#075):\" }\n\
        grid (columns: \"12\", gap: \"12\") {\n",
        );
        for id in ids {
            idx_sml.push_str(&format!(
                "            card \"Zen Garden #{}\" (span: 4, padding: \"14px\") {{\n\
                row {{\n\
                    button \"Open #{}\" (href: \"zen_{}.space\")\n\
                    link \"Original Web\" (href: \"https://csszengarden.com/{}/\")\n\
                }}\n\
            }}\n",
                id, id, id, id
            ));
        }
        idx_sml.push_str("        }\n    }\n}\n");
        std::fs::write(out_dir.join("zen_pg9_index.space"), idx_sml).expect("write index .space");
    }

    #[test]
    fn test_zengarden_pages_6_10_11_12_13_audit_and_export() {
        let batch_root = std::path::Path::new("/tmp/zengarden_batch");
        if !batch_root.exists() {
            return;
        }
        let media_root = std::path::Path::new(
            "/Users/annesaxon/.gemini/antigravity/scratch/space_browser/media",
        );
        let page_specs: &[(&str, &str, std::ops::RangeInclusive<u32>)] = &[
            ("pg6", "Page 6 (#113–#130)", 113..=130),
            ("pg10", "Page 10 (#040–#057)", 40..=57),
            ("pg11", "Page 11 (#022–#039)", 22..=39),
            ("pg12", "Page 12 (#004–#021)", 4..=21),
            ("pg13", "Page 13 (#001–#003)", 1..=3),
        ];

        let mut total_ok = 0usize;
        let mut total_grid = 0usize;
        let mut total_mid = 0usize;
        let mut total_anc = 0usize;
        let mut total_imgs = 0usize;
        let mut total_ms = 0u128;

        for (pg_key, pg_title, range) in page_specs {
            let in_dir = batch_root.join(pg_key);
            if !in_dir.exists() {
                continue;
            }
            let out_dir = media_root.join(format!("zengarden_{}", pg_key));
            let _ = std::fs::create_dir_all(&out_dir);

            let mut pg_ids: Vec<String> = Vec::new();
            let mut pg_grid = 0usize;
            let mut pg_mid = 0usize;
            let mut pg_anc = 0usize;
            let mut pg_imgs = 0usize;

            for num in range.clone() {
                let id = format!("{:03}", num);
                let html_path = in_dir.join(format!("{}.html", id));
                let css_path = in_dir.join(format!("{}.css", id));
                if !html_path.exists() || !css_path.exists() {
                    continue;
                }
                let html = String::from_utf8_lossy(&std::fs::read(&html_path).expect("read html"))
                    .into_owned();
                let css = String::from_utf8_lossy(&std::fs::read(&css_path).expect("read css"))
                    .into_owned();
                let base = format!("https://csszengarden.com/{}/", id);
                let combined =
                    html.replace("</head>", &format!("<style>\n{}\n</style></head>", css));
                let t0 = std::time::Instant::now();
                let sml = convert_html_to_sml_with_base(&combined, Some(&base));
                let ms = t0.elapsed().as_millis();
                total_ms += ms;

                let mut parser = SmlParser::new(&sml);
                let ast = parser.parse_document().unwrap_or_else(|e| {
                    panic!(
                        "{} Design #{} failed SML parse: {}\n{}",
                        pg_key,
                        id,
                        e,
                        &sml[..sml.len().min(1200)]
                    );
                });

                let has_grid = sml.contains("grid (columns: \"12\"");
                let has_lock_mid = sml.contains("lock_middle: \"true\"");
                let img_count = sml.matches("image (src:").count();
                let anchored_bgs = sml.matches("bg_mode: \"top-").count()
                    + sml.matches("bg_mode: \"bottom-").count()
                    + sml.matches("bg_mode: \"center\"").count();
                let has_navbar = sml.contains("navbar (") || sml.contains("navbar \"");
                let has_entity = sml.contains("&rsaquo;")
                    || sml.contains("&raquo;")
                    || sml.contains("&mdash;");

                assert!(!ast.children.is_empty(), "Design #{} empty AST", id);
                assert!(
                    !has_navbar,
                    "Design #{} turned sidebar <nav> into horizontal navbar!",
                    id
                );
                assert!(!has_entity, "Design #{} left undecoded HTML entity!", id);

                if has_grid {
                    pg_grid += 1;
                    total_grid += 1;
                }
                if has_lock_mid {
                    pg_mid += 1;
                    total_mid += 1;
                }
                pg_anc += anchored_bgs;
                total_anc += anchored_bgs;
                pg_imgs += img_count;
                total_imgs += img_count;
                total_ok += 1;
                pg_ids.push(id.clone());

                let out_path = out_dir.join(format!("zen_{}.space", id));
                std::fs::write(&out_path, &sml).expect("write .space file");
            }

            println!(
                "{:4} ({:2} designs): grid={:2}/{:2} | center_lock={:2} | imgs={:3} | anchored_bgs={:3}",
                pg_key,
                pg_ids.len(),
                pg_grid,
                pg_ids.len(),
                pg_mid,
                pg_imgs,
                pg_anc
            );

            let mut idx_sml = format!(
                "space \"CSS Zen Garden — {} Translated Gallery\" (version: \"0.9.0\", author: \"SpaceBrowser HTML Translator\", hide_author: true) {{\n\
    @theme {{\n\
        mode: dark\n\
        background: #0b1020\n\
        surface: #131b30\n\
        accent: #38bdf8\n\
        text_primary: #f1f5f9\n\
        text_muted: #94a3b8\n\
        border: rgba(56, 189, 248, 0.28)\n\
    }}\n\
    panel \"Translated CSS Zen Garden {} ({} Designs)\" (span: 12, max_width: \"900px\", lock_middle: \"true\", position: \"center\", padding: \"22px\") {{\n\
        row {{\n\
            button \"← All Zen Garden Galleries\" (href: \"../zengarden_all_index.space\")\n\
        }}\n\
        grid (columns: \"12\", gap: \"12\") {{\n",
                pg_title,
                pg_title,
                pg_ids.len()
            );
            for id in &pg_ids {
                idx_sml.push_str(&format!(
                    "            card \"Zen Garden #{}\" (span: 4, padding: \"14px\") {{\n\
                row {{\n\
                    button \"Open #{}\" (href: \"zen_{}.space\")\n\
                    link \"Original Web\" (href: \"https://csszengarden.com/{}/\")\n\
                }}\n\
            }}\n",
                    id, id, id, id
                ));
            }
            idx_sml.push_str("        }\n    }\n}\n");
            std::fs::write(out_dir.join(format!("zen_{}_index.space", pg_key)), idx_sml)
                .expect("write page index");
        }

        // Write master index linking Pages 6, 7, 8, 9, 10, 11, 12, 13
        let master = r#"space "CSS Zen Garden — Master Translated Archive (129 Designs)" (version: "0.9.0", author: "SpaceBrowser HTML Translator", hide_author: true) {
    @theme {
        mode: dark
        background: #0b1020
        surface: #131b30
        accent: #38bdf8
        text_primary: #f1f5f9
        text_muted: #94a3b8
        border: rgba(56, 189, 248, 0.28)
    }
    panel "CSS Zen Garden Translated Galleries (Pages 6–13)" (span: 12, max_width: "920px", lock_middle: "true", position: "center", padding: "24px") {
        p { "Browse 129 classic CSS Zen Garden designs translated from live HTML + CSS into native .space pages:" }
        grid (columns: "12", gap: "14") {
            card "Page 6 (#113–#130)" (span: 6, padding: "16px") {
                button "Open Page 6 Gallery (18)" (href: "zengarden_pg6/zen_pg6_index.space")
            }
            card "Page 7 (#094–#112)" (span: 6, padding: "16px") {
                button "Open Page 7 Gallery (18)" (href: "zengarden_pg7/zen_pg7_index.space")
            }
            card "Page 8 (#076–#093)" (span: 6, padding: "16px") {
                button "Open Page 8 Gallery (18)" (href: "zengarden_pg8/zen_pg8_index.space")
            }
            card "Page 9 (#058–#075)" (span: 6, padding: "16px") {
                button "Open Page 9 Gallery (18)" (href: "zengarden_pg9/zen_pg9_index.space")
            }
            card "Page 10 (#040–#057)" (span: 6, padding: "16px") {
                button "Open Page 10 Gallery (18)" (href: "zengarden_pg10/zen_pg10_index.space")
            }
            card "Page 11 (#022–#039)" (span: 6, padding: "16px") {
                button "Open Page 11 Gallery (18)" (href: "zengarden_pg11/zen_pg11_index.space")
            }
            card "Page 12 (#004–#021)" (span: 6, padding: "16px") {
                button "Open Page 12 Gallery (18)" (href: "zengarden_pg12/zen_pg12_index.space")
            }
            card "Page 13 (#001–#003)" (span: 6, padding: "16px") {
                button "Open Page 13 Gallery (3)" (href: "zengarden_pg13/zen_pg13_index.space")
            }
        }
    }
}
"#;
        std::fs::write(media_root.join("zengarden_all_index.space"), master)
            .expect("write master index");

        println!(
            "BATCH TOTAL: {}/75 passed in {}ms (avg {:.1}ms/page) | grids={} | center_locks={} | imgs={} | anchored_bgs={}",
            total_ok,
            total_ms,
            total_ms as f64 / total_ok.max(1) as f64,
            total_grid,
            total_mid,
            total_imgs,
            total_anc
        );
        assert_eq!(total_ok, 75, "Expected all 75 designs from pages 6, 10-13");
    }
}
