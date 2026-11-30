use std::collections::HashMap;

#[derive(Debug, Clone)]
pub enum SmlContentItem {
    Text(String),
    Child(SmlNode),
}

#[derive(Debug, Clone, Default)]
pub struct SmlNode {
    pub kind: String,
    pub title: Option<String>,
    pub attrs: HashMap<String, String>,
    pub props: HashMap<String, String>,
    pub body_text: Vec<String>,
    pub children: Vec<SmlNode>,
    pub items: Vec<SmlContentItem>,
}

impl SmlNode {
    pub fn attr_or_prop(&self, key: &str) -> Option<&str> {
        self.attrs
            .get(key)
            .or_else(|| self.props.get(key))
            .map(|s| s.as_str())
    }

    pub fn clean_prop(&self, key: &str) -> Option<String> {
        self.attr_or_prop(key).map(|raw| {
            let trimmed = raw.trim().trim_matches('"').trim_matches('\'');
            if trimmed.starts_with("http://")
                || trimmed.starts_with("https://")
                || trimmed.starts_with("space://")
                || trimmed.starts_with("file://")
                || trimmed.starts_with("data:")
                || trimmed.starts_with("mailto:")
            {
                return trimmed.to_string();
            }
            if trimmed.ends_with(')') {
                if let Some(open_idx) = trimmed.rfind('(') {
                    if trimmed[open_idx..].contains(':') {
                        return trimmed[..open_idx]
                            .trim()
                            .trim_matches('"')
                            .trim_matches('\'')
                            .to_string();
                    }
                }
            }
            trimmed.to_string()
        })
    }

    pub fn raw_prop_clean(&self, key: &str) -> Option<String> {
        self.attr_or_prop(key).map(|raw| {
            if let Some(s) = raw
                .strip_prefix('"')
                .and_then(|s| s.strip_suffix('"'))
                .or_else(|| raw.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')))
            {
                return s.to_string();
            }
            let trimmed_outer = raw.trim();
            if let Some(s) = trimmed_outer
                .strip_prefix('"')
                .and_then(|s| s.strip_suffix('"'))
                .or_else(|| {
                    trimmed_outer
                        .strip_prefix('\'')
                        .and_then(|s| s.strip_suffix('\''))
                })
            {
                return s.to_string();
            }
            raw.trim_matches('"').trim_matches('\'').to_string()
        })
    }

    pub fn bool_prop(&self, key: &str, default: bool) -> bool {
        match self.attr_or_prop(key) {
            Some(v) => {
                let s = v.trim().trim_matches('"').to_ascii_lowercase();
                matches!(s.as_str(), "true" | "1" | "yes" | "open" | "checked" | "")
            }
            None => default,
        }
    }

    pub fn f32_prop(&self, key: &str) -> Option<f32> {
        self.attr_or_prop(key).and_then(|v| {
            v.trim()
                .trim_matches('"')
                .trim_end_matches("px")
                .trim_end_matches('%')
                .trim()
                .parse::<f32>()
                .ok()
        })
    }

    /// Parses an explicit non-percentage pixel/rem/em length (returning `None` for `"100%"` or `"auto"`).
    pub fn explicit_px_prop(&self, key: &str) -> Option<f32> {
        self.attr_or_prop(key).and_then(|v| {
            let s = v.trim().trim_matches('"').trim_matches('\'').trim();
            if s.is_empty()
                || s.ends_with('%')
                || matches!(
                    s.to_ascii_lowercase().as_str(),
                    "auto" | "none" | "initial" | "inherit"
                )
            {
                return None;
            }
            let lower = s.to_ascii_lowercase();
            if let Some(rem) = lower.strip_suffix("rem") {
                return rem.trim().parse::<f32>().ok().map(|n| n * 16.0_f32);
            }
            if let Some(em) = lower.strip_suffix("em") {
                return em.trim().parse::<f32>().ok().map(|n| n * 16.0_f32);
            }
            lower
                .trim_end_matches("px")
                .trim()
                .parse::<f32>()
                .ok()
        })
    }

    /// Resolves a CSS/SML dimension (`"100%"`, `"50%"`, `"640px"`, `"40rem"`, `"auto"`) against `reference_px`.
    pub fn resolve_dim_px(&self, key: &str, reference_px: f32) -> Option<f32> {
        self.attr_or_prop(key).and_then(|v| {
            let s = v.trim().trim_matches('"').trim_matches('\'').trim();
            if s.is_empty()
                || matches!(
                    s.to_ascii_lowercase().as_str(),
                    "auto" | "none" | "initial" | "inherit"
                )
            {
                return None;
            }
            if let Some(pct_str) = s.strip_suffix('%') {
                return pct_str
                    .trim()
                    .parse::<f32>()
                    .ok()
                    .map(|pct| (pct / 100.0_f32) * reference_px);
            }
            self.explicit_px_prop(key)
        })
    }

    pub fn span(&self) -> usize {
        self.attr_or_prop("span")
            .or_else(|| self.attr_or_prop("colspan"))
            .and_then(|v| v.trim().trim_matches('"').parse::<usize>().ok())
            .unwrap_or(12)
            .clamp(1, 12)
    }
}

/// Parses an aspect ratio string such as `"3-4"`, `"3:4"`, `"16-8"`, `"16:8"`, `"16-9"`,
/// `"4-3"`, `"1-1"`, `"3-2"`, `"21-9"`, `"square"`, `"native"`, or `"free"`.
pub fn parse_aspect_ratio_str(raw: &str, native_aspect: Option<f32>) -> Option<f32> {
    let clean = raw.trim().trim_matches('"').trim().to_ascii_lowercase();
    if clean.is_empty() || matches!(clean.as_str(), "free" | "none" | "unlocked" | "custom") {
        return None;
    }
    if matches!(clean.as_str(), "native" | "original" | "auto") {
        return native_aspect.filter(|r| *r > 0.05 && *r < 20.0);
    }
    if clean == "square" {
        return Some(1.0);
    }
    for sep in [':', '-', '/', 'x'] {
        if let Some((w_str, h_str)) = clean.split_once(sep) {
            if let (Ok(w), Ok(h)) = (w_str.trim().parse::<f32>(), h_str.trim().parse::<f32>()) {
                if w > 0.0 && h > 0.0 {
                    return Some((w / h).clamp(0.1, 10.0));
                }
            }
        }
    }
    if let Ok(r) = clean.parse::<f32>() {
        if r > 0.1 && r < 10.0 {
            return Some(r);
        }
    }
    None
}

/// Computes the `(pic_w, pic_h)` display dimensions for a gallery item inside a card column
/// of available inner width `card_inner_w`, honoring `ratio` / `aspect_ratio`, `width` / `item_width`,
/// `height` / `item_height`, and `pic_scale` on either the individual `item` or parent `gallery`.
pub fn compute_gallery_item_picture_size(
    gallery_node: &SmlNode,
    item_node: &SmlNode,
    card_inner_w: f32,
    zoom: f32,
    native_aspect: Option<f32>,
) -> (f32, f32) {
    let avail_w = card_inner_w.max(36.0);
    let ratio_str = item_node
        .raw_prop_clean("ratio")
        .or_else(|| item_node.raw_prop_clean("aspect_ratio"))
        .or_else(|| gallery_node.raw_prop_clean("ratio"))
        .or_else(|| gallery_node.raw_prop_clean("aspect_ratio"));
    let full_res = item_node.bool_prop("full_resolution", false)
        || gallery_node.bool_prop("full_resolution", false);
    let locked_ratio = ratio_str
        .as_deref()
        .and_then(|s| parse_aspect_ratio_str(s, native_aspect))
        .or_else(|| {
            if full_res {
                native_aspect.filter(|r| *r > 0.05 && *r < 20.0)
            } else {
                None
            }
        });

    let raw_w_str = item_node
        .raw_prop_clean("width")
        .or_else(|| item_node.raw_prop_clean("pic_width"))
        .or_else(|| gallery_node.raw_prop_clean("item_width"))
        .or_else(|| gallery_node.raw_prop_clean("pic_width"));
    let scale_pct = item_node
        .f32_prop("pic_scale")
        .or_else(|| gallery_node.f32_prop("pic_scale"))
        .map(|p| (p / 100.0).clamp(0.15, 1.0));

    let explicit_w: Option<f32> = if let Some(s) = raw_w_str.as_deref() {
        let st = s.trim();
        if let Some(pct_str) = st.strip_suffix('%') {
            pct_str
                .trim()
                .parse::<f32>()
                .ok()
                .map(|p| (avail_w * (p / 100.0).clamp(0.15, 1.0)).max(36.0))
        } else {
            st.trim_end_matches("px")
                .trim()
                .parse::<f32>()
                .ok()
                .filter(|v| *v > 0.0)
                .map(|v| (v * zoom).clamp(36.0, avail_w))
        }
    } else {
        scale_pct.map(|sc| (avail_w * sc).max(36.0))
    };

    let explicit_h: Option<f32> = item_node
        .f32_prop("height")
        .or_else(|| item_node.f32_prop("pic_height"))
        .or_else(|| gallery_node.f32_prop("item_height"))
        .or_else(|| gallery_node.f32_prop("pic_height"))
        .filter(|v| *v > 0.0)
        .map(|v| (v * zoom).clamp(36.0, 960.0));

    if let Some(r) = locked_ratio {
        let max_w = explicit_w.unwrap_or(avail_w).min(avail_w).max(36.0);
        if let Some(req_h) = explicit_h {
            let w_from_h = req_h * r;
            if w_from_h <= max_w + 0.5 {
                let pw = w_from_h.max(36.0);
                let ph = (pw / r).clamp(36.0, 960.0);
                (pw, ph)
            } else {
                let pw = max_w;
                let ph = (pw / r).clamp(36.0, 960.0);
                (pw, ph)
            }
        } else {
            let pw = max_w;
            let ph = (pw / r).clamp(36.0, 960.0);
            (pw, ph)
        }
    } else {
        let pw = explicit_w.unwrap_or(avail_w).min(avail_w).max(36.0);
        let ph = explicit_h
            .unwrap_or((140.0 * zoom).max(36.0))
            .clamp(36.0, 960.0);
        (pw, ph)
    }
}

/// Collects all image slide URLs/paths for a `<banner>` node (supports single-image `src` as well
/// as multi-image slideshow banners via `images: "a.jpg, b.jpg"`, `slides: "..."`, `src2`..`src8`,
/// or child `<slide src="...">` / `<image src="...">` / `<item src="...">` elements).
pub fn collect_banner_slides(node: &SmlNode) -> Vec<String> {
    let mut slides: Vec<String> = Vec::new();
    let mut push_unique = |s: &str| {
        let trimmed = s.trim().trim_matches('"').trim_matches('\'').trim();
        if !trimmed.is_empty() && !slides.iter().any(|existing| existing == trimmed) {
            slides.push(trimmed.to_string());
        }
    };

    if let Some(s0) = node
        .clean_prop("src")
        .or_else(|| node.clean_prop("background_image"))
    {
        for part in s0.split(['|', ';']) {
            push_unique(part);
        }
    }

    for list_key in ["images", "slides", "pictures", "gallery"] {
        if let Some(raw_list) = node.raw_prop_clean(list_key) {
            for part in raw_list.split([',', ';', '|', '\n']) {
                push_unique(part);
            }
        }
    }

    for numbered_key in [
        "src1", "src2", "src3", "src4", "src5", "src6", "src7", "src8",
        "image1", "image2", "image3", "image4", "image5", "image6",
        "slide1", "slide2", "slide3", "slide4", "slide5", "slide6",
    ] {
        if let Some(sn) = node.clean_prop(numbered_key) {
            push_unique(&sn);
        }
    }

    for child in &node.children {
        if matches!(
            child.kind.as_str(),
            "slide" | "image" | "img" | "picture" | "item"
        ) {
            if let Some(csrc) = child.clean_prop("src") {
                push_unique(&csrc);
            }
        }
    }

    slides
}

/// Parses the slideshow advance interval in seconds for a multi-image `<banner>` node
/// (`interval`, `slide_time`, `delay`, `timer`, or `duration`). Supports `"4s"`, `"4.5"`,
/// or `"4000ms"`, defaulting to `4.0` seconds.
pub fn parse_banner_slide_interval_secs(node: &SmlNode) -> f64 {
    for key in ["interval", "slide_time", "delay", "timer", "duration"] {
        if let Some(raw) = node.attr_or_prop(key) {
            let s = raw.trim().trim_matches('"').trim_matches('\'').trim().to_ascii_lowercase();
            if s.is_empty() {
                continue;
            }
            if let Some(ms_str) = s.strip_suffix("ms") {
                if let Ok(ms) = ms_str.trim().parse::<f64>() {
                    if ms > 0.0 {
                        return (ms / 1000.0).clamp(0.5, 120.0);
                    }
                }
            }
            let sec_str = s
                .trim_end_matches("seconds")
                .trim_end_matches("second")
                .trim_end_matches("secs")
                .trim_end_matches("sec")
                .trim_end_matches('s')
                .trim();
            if let Ok(v) = sec_str.parse::<f64>() {
                if v > 0.0 {
                    let secs = if v >= 250.0 { v / 1000.0 } else { v };
                    return secs.clamp(0.5, 120.0);
                }
            }
        }
    }
    4.0
}

impl SmlNode {

    pub fn get_by_path(&self, path: &[usize]) -> Option<&SmlNode> {
        let mut cur = self;
        for &idx in path {
            cur = cur.children.get(idx)?;
        }
        Some(cur)
    }

    pub fn get_by_path_mut(&mut self, path: &[usize]) -> Option<&mut SmlNode> {
        let mut cur = self;
        for &idx in path {
            cur = cur.children.get_mut(idx)?;
        }
        Some(cur)
    }

    /// Sets an attribute in `(key: val)` if the node already uses attrs or is a structural tag,
    /// also removing duplicate keys from `props` so there is a single source of truth.
    pub fn set_attr_clean(&mut self, key: &str, val: impl Into<String>) {
        let v = val.into();
        self.props.remove(key);
        self.attrs.insert(key.to_string(), v);
    }

    /// Sets a block property `key: val` inside `{ ... }`, removing duplicate keys from `attrs`.
    pub fn set_prop_clean(&mut self, key: &str, val: impl Into<String>) {
        let v = val.into();
        self.attrs.remove(key);
        self.props.insert(key.to_string(), v);
    }

    /// Sets a quoted string property `key: "val"`, removing duplicate keys from `attrs`.
    pub fn set_prop_quoted(&mut self, key: &str, val: &str) {
        let clean = val.trim().trim_matches('"');
        self.set_prop_clean(key, format!("\"{}\"", clean));
    }

    pub fn push_child(&mut self, child: SmlNode) {
        self.items.push(SmlContentItem::Child(child.clone()));
        self.children.push(child);
    }

    pub fn push_body_text(&mut self, text: impl Into<String>) {
        let s = text.into();
        self.body_text.push(s.clone());
        self.items.push(SmlContentItem::Text(s));
    }

    /// Keeps `items`, `body_text`, and `children` strictly synchronized across tree edits.
    pub fn sync_items_recursive(&mut self) {
        for child in &mut self.children {
            child.sync_items_recursive();
        }
        let child_slots = self
            .items
            .iter()
            .filter(|it| matches!(it, SmlContentItem::Child(_)))
            .count();
        let text_slots = self
            .items
            .iter()
            .filter(|it| matches!(it, SmlContentItem::Text(_)))
            .count();

        if child_slots == self.children.len() && text_slots == self.body_text.len() {
            let mut c_idx = 0usize;
            let mut t_idx = 0usize;
            for item in &mut self.items {
                match item {
                    SmlContentItem::Child(slot) => {
                        *slot = self.children[c_idx].clone();
                        c_idx += 1;
                    }
                    SmlContentItem::Text(slot) => {
                        *slot = self.body_text[t_idx].clone();
                        t_idx += 1;
                    }
                }
            }
        } else {
            self.items.clear();
            for txt in &self.body_text {
                self.items.push(SmlContentItem::Text(txt.clone()));
            }
            for ch in &self.children {
                self.items.push(SmlContentItem::Child(ch.clone()));
            }
        }
    }

    /// Serializes this `SmlNode` AST back into clean, formatted, human-readable SML source code.
    pub fn to_sml_string(&self) -> String {
        let mut cloned = self.clone();
        cloned.sync_items_recursive();
        let mut out = String::new();
        cloned.write_sml(&mut out, 0);
        out
    }

    fn write_sml(&self, out: &mut String, indent: usize) {
        let pad = "    ".repeat(indent);
        out.push_str(&pad);
        out.push_str(&self.kind);

        if let Some(title) = &self.title {
            out.push_str(" \"");
            out.push_str(&escape_sml_string(title));
            out.push('"');
        }

        if !self.attrs.is_empty() {
            out.push_str(" (");
            let ordered_attrs = ordered_keys(&self.attrs, ATTR_PRIORITY);
            for (idx, k) in ordered_attrs.iter().enumerate() {
                if idx > 0 {
                    out.push_str(", ");
                }
                if let Some(v) = self.attrs.get(*k) {
                    out.push_str(k);
                    out.push_str(": ");
                    out.push_str(&format_sml_value(k, v));
                }
            }
            out.push(')');
        }

        let has_block = !self.props.is_empty() || !self.items.is_empty();
        if !has_block {
            out.push('\n');
            return;
        }

        out.push_str(" {\n");
        let inner_pad = "    ".repeat(indent + 1);

        let ordered_props = ordered_keys(&self.props, PROP_PRIORITY);
        for k in ordered_props {
            if let Some(v) = self.props.get(k) {
                out.push_str(&inner_pad);
                out.push_str(k);
                out.push_str(": ");
                out.push_str(&format_sml_value(k, v));
                out.push('\n');
            }
        }

        for item in &self.items {
            match item {
                SmlContentItem::Text(txt) => {
                    out.push_str(&inner_pad);
                    out.push('"');
                    out.push_str(&escape_sml_string(txt));
                    out.push_str("\"\n");
                }
                SmlContentItem::Child(child) => {
                    child.write_sml(out, indent + 1);
                }
            }
        }

        out.push_str(&pad);
        out.push_str("}\n");
    }

    /// Collects all plain text from `title`, `body_text`, and nested inline children.
    pub fn plain_text(&self) -> String {
        let mut parts = Vec::new();
        if let Some(t) = &self.title {
            if !t.is_empty() {
                parts.push(t.clone());
            }
        }
        for item in &self.items {
            match item {
                SmlContentItem::Text(s) => {
                    if !s.is_empty() {
                        parts.push(s.clone());
                    }
                }
                SmlContentItem::Child(c) => {
                    let sub = c.plain_text();
                    if !sub.is_empty() {
                        parts.push(sub);
                    }
                }
            }
        }
        parts.join(" ")
    }
}

pub struct SmlParser<'a> {
    input: &'a str,
    pos: usize,
}

/// Strips an optional outer Markdown fenced code block (e.g. ```` ```sml ... ``` ```` or
/// ```` ```space ... ``` ````) so `.sml.md` and `.space.md` files work identically whether
/// saved as plain SML or wrapped inside a Markdown code block.
pub fn strip_optional_markdown_fence(raw: &str) -> &str {
    let trimmed = raw.trim_start_matches('\u{feff}').trim();
    if let Some(after_open) = trimmed.strip_prefix("```") {
        if let Some(nl_idx) = after_open.find('\n') {
            let fence_lang = after_open[..nl_idx].trim();
            if fence_lang
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.')
            {
                let body = &after_open[nl_idx + 1..];
                if let Some(stripped_end) = body.trim_end().strip_suffix("```") {
                    return stripped_end.trim();
                }
            }
        }
    }
    raw
}

/// Checks whether a text payload looks like a Spatial Markup Language (`.space` / `.sml`) document,
/// even when served by a generic HTTP host as `application/octet-stream` or `text/plain`.
pub fn looks_like_sml_document(raw: &str) -> bool {
    let mut lexer = SmlParser::new(raw);
    lexer.skip_ws_and_comments();
    let Ok(first_ident) = lexer.consume_identifier() else {
        return false;
    };
    if !first_ident.eq_ignore_ascii_case("space") {
        return false;
    }
    lexer.skip_ws_and_comments();
    matches!(lexer.peek_char(), Some('"') | Some('(') | Some('{'))
}

impl<'a> SmlParser<'a> {
    pub fn new(input: &'a str) -> Self {
        Self {
            input: strip_optional_markdown_fence(input),
            pos: 0,
        }
    }

    pub fn parse_document(&mut self) -> Result<SmlNode, String> {
        if self.input.starts_with('\u{feff}') {
            self.pos += '\u{feff}'.len_utf8();
        }
        self.skip_ws_and_comments();
        if self.is_eof() {
            return Err("Empty SML document".into());
        }
        let root = self.parse_node()?;
        self.skip_ws_and_comments();
        if !self.is_eof() {
            let snippet: String = self.input[self.pos..].chars().take(24).collect();
            return Err(format!(
                "Unexpected trailing tokens after root block near byte {} ('{}')",
                self.pos,
                snippet.trim()
            ));
        }
        Ok(root)
    }

    /// Fault-tolerant SML document parser (HTML-style error recovery).
    /// Even if a `.space` webpage has unclosed `{` braces, extra `}` braces, unclosed quotes `"`,
    /// unclosed `(...)` attribute lists, stray tokens/punctuation, or a missing `space` root wrapper,
    /// this recovers and returns a renderable `SmlNode` root along with any non-fatal syntax warnings.
    pub fn parse_document_lossy(&mut self) -> (SmlNode, Vec<String>) {
        if self.input.starts_with('\u{feff}') {
            self.pos += '\u{feff}'.len_utf8();
        }
        let mut warnings = Vec::new();
        let mut top_nodes = Vec::new();

        while !self.is_eof() {
            self.skip_ws_and_comments();
            if self.is_eof() {
                break;
            }
            if self.peek_char() == Some('}') {
                warnings.push(format!("Skipped extra closing '}}' near byte {}", self.pos));
                self.advance();
                continue;
            }
            let before = self.pos;
            if let Some(node) = self.parse_node_lossy(&mut warnings) {
                top_nodes.push(node);
            } else {
                self.skip_broken_token_or_line(&mut warnings);
            }
            if self.pos <= before && !self.is_eof() {
                self.advance();
            }
        }

        if top_nodes.is_empty() {
            warnings.push("Empty or unrecoverable SML document".to_string());
            return (
                SmlNode {
                    kind: "space".to_string(),
                    title: Some("Recovered Space Page".to_string()),
                    ..Default::default()
                },
                warnings,
            );
        }

        if top_nodes.len() == 1 && top_nodes[0].kind.eq_ignore_ascii_case("space") {
            let mut root = top_nodes.remove(0);
            root.kind = "space".to_string();
            return (root, warnings);
        }

        // If the first node is `space` and extra nodes followed after a premature `}`, merge them in!
        if top_nodes[0].kind.eq_ignore_ascii_case("space") {
            let mut root = top_nodes.remove(0);
            root.kind = "space".to_string();
            for extra in top_nodes {
                if extra.kind.eq_ignore_ascii_case("space") {
                    for c in extra.children {
                        root.push_child(c);
                    }
                    for t in extra.body_text {
                        root.push_body_text(t);
                    }
                } else if !extra.kind.starts_with('@')
                    && !matches!(extra.kind.as_str(), "navbar" | "nav" | "grid" | "web_stage")
                {
                    if let Some(grid) = root
                        .children
                        .iter_mut()
                        .find(|c| c.kind == "grid" || c.kind == "web_stage")
                    {
                        grid.push_child(extra);
                    } else {
                        root.push_child(extra);
                    }
                } else {
                    root.push_child(extra);
                }
            }
            return (root, warnings);
        }

        // Otherwise the author omitted the outer `space "..." { ... }` wrapper — wrap all top nodes cleanly!
        warnings.push("Missing root 'space' block — wrapped top-level elements automatically".to_string());
        let mut root = SmlNode {
            kind: "space".to_string(),
            title: Some("Recovered Space Page".to_string()),
            ..Default::default()
        };
        for node in top_nodes {
            root.push_child(node);
        }
        (root, warnings)
    }

    fn parse_node_lossy(&mut self, warnings: &mut Vec<String>) -> Option<SmlNode> {
        self.skip_ws_and_comments();
        if self.is_eof() {
            return None;
        }
        // If a stray quoted string sits at block level, wrap it in a `<p>` node so it still renders!
        if matches!(self.peek_char(), Some('"' | '\'')) {
            let txt = self.consume_quoted_string_lossy(warnings);
            let mut p = SmlNode {
                kind: "p".to_string(),
                ..Default::default()
            };
            p.push_body_text(txt);
            return Some(p);
        }

        let Ok(kind) = self.consume_identifier() else {
            return None;
        };
        self.skip_ws_and_comments();

        let title = if matches!(self.peek_char(), Some('"' | '\'')) {
            Some(self.consume_quoted_string_lossy(warnings))
        } else {
            None
        };
        self.skip_ws_and_comments();

        let attrs = if self.peek_char() == Some('(') {
            self.consume_parens_map_lossy(warnings)
        } else {
            HashMap::new()
        };
        self.skip_ws_and_comments();

        let mut node = SmlNode {
            kind,
            title,
            attrs,
            ..Default::default()
        };

        if self.peek_char() == Some('{') {
            self.advance();
            loop {
                self.skip_ws_and_comments();
                if self.is_eof() {
                    warnings.push(format!(
                        "Unclosed '{{' in block '{}' — auto-closed at end of file",
                        node.kind
                    ));
                    break;
                }
                if self.peek_char() == Some('}') {
                    self.advance();
                    break;
                }

                if matches!(self.peek_char(), Some('"' | '\'')) {
                    let txt = self.consume_quoted_string_lossy(warnings);
                    node.body_text.push(txt.clone());
                    node.items.push(SmlContentItem::Text(txt));
                    continue;
                }

                let saved_pos = self.pos;
                match self.consume_identifier() {
                    Ok(ident) => {
                        self.skip_ws_and_comments();
                        if self.peek_char() == Some(':') || self.peek_char() == Some('=') {
                            self.advance();
                            let val = self.consume_property_value();
                            node.props.insert(ident, val);
                        } else if matches!(
                            self.peek_char(),
                            Some('"' | '\'' | '(' | '{')
                        ) || self.is_known_block_or_leaf_kind(&ident)
                        {
                            self.pos = saved_pos;
                            if let Some(child) = self.parse_node_lossy(warnings) {
                                node.items.push(SmlContentItem::Child(child.clone()));
                                node.children.push(child);
                            } else if self.pos <= saved_pos {
                                self.skip_broken_token_or_line(warnings);
                            }
                        } else {
                            // Stray identifier without `:`, `(`, `"`, or `{` — skip the broken token/line
                            warnings.push(format!(
                                "Skipped malformed token '{}' inside <{}> near byte {}",
                                ident, node.kind, saved_pos
                            ));
                            self.skip_to_end_of_broken_statement();
                        }
                    }
                    Err(_) => {
                        self.skip_broken_token_or_line(warnings);
                    }
                }
                if self.pos <= saved_pos && !self.is_eof() {
                    self.advance();
                }
            }
        }

        Some(node)
    }

    fn is_known_block_or_leaf_kind(&self, ident: &str) -> bool {
        matches!(
            ident.to_ascii_lowercase().as_str(),
            "space"
                | "@theme"
                | "@state"
                | "@ambient"
                | "@meta"
                | "navbar"
                | "nav"
                | "nav_link"
                | "grid"
                | "web_stage"
                | "panel"
                | "card"
                | "hero"
                | "banner"
                | "slide"
                | "section"
                | "article"
                | "div"
                | "container"
                | "row"
                | "form"
                | "input"
                | "button"
                | "link"
                | "a"
                | "select"
                | "option"
                | "optgroup"
                | "label"
                | "output"
                | "h1"
                | "h2"
                | "h3"
                | "h4"
                | "h5"
                | "h6"
                | "heading"
                | "p"
                | "text"
                | "span"
                | "strong"
                | "b"
                | "em"
                | "i"
                | "u"
                | "pre"
                | "code"
                | "blockquote"
                | "ul"
                | "ol"
                | "li"
                | "dl"
                | "dt"
                | "dd"
                | "image"
                | "img"
                | "picture"
                | "sticker"
                | "gif"
                | "rollover_button"
                | "pic_button"
                | "image_map"
                | "map_image"
                | "mapped_image"
                | "hotspot"
                | "area"
                | "zone"
                | "gallery"
                | "item"
                | "video"
                | "deck"
                | "track"
                | "table"
                | "thead"
                | "tbody"
                | "tfoot"
                | "tr"
                | "th"
                | "td"
                | "caption"
                | "sql_table"
                | "sql_repeat"
                | "sql_cards"
                | "sql_template"
                | "sql_view"
                | "datatable"
                | "sql"
                | "portals"
                | "portal"
                | "guestbook"
                | "entry"
                | "email"
                | "mailto"
                | "download"
                | "details"
                | "accordion"
                | "summary"
                | "badge"
                | "tag"
                | "meter"
                | "progress"
                | "canvas"
                | "divider"
                | "hr"
                | "spacer"
                | "br"
                | "wbr"
                | "svg"
        )
    }

    fn skip_broken_token_or_line(&mut self, warnings: &mut Vec<String>) {
        if self.is_eof() {
            return;
        }
        let start = self.pos;
        let snippet: String = self.input[self.pos..]
            .chars()
            .take_while(|c| *c != '\n' && *c != '\r' && *c != '}')
            .take(28)
            .collect();
        warnings.push(format!(
            "Skipped invalid syntax '{}' near byte {}",
            snippet.trim(),
            start
        ));
        self.skip_to_end_of_broken_statement();
        if self.pos <= start && !self.is_eof() {
            self.advance();
        }
    }

    fn skip_to_end_of_broken_statement(&mut self) {
        while let Some(ch) = self.peek_char() {
            if ch == '\n' || ch == '\r' || ch == ';' {
                self.advance();
                break;
            }
            if ch == '}' || ch == '{' {
                break;
            }
            self.advance();
        }
    }

    fn consume_quoted_string_lossy(&mut self, warnings: &mut Vec<String>) -> String {
        let Some(quote_ch) = self.peek_char().filter(|c| *c == '"' || *c == '\'') else {
            return String::new();
        };
        self.advance();
        let mut out = String::new();
        while let Some(ch) = self.peek_char() {
            if ch == '\n' || ch == '\r' {
                // Check if this string was accidentally left unclosed at the end of the line
                warnings.push("Unclosed string literal — auto-closed at end of line".to_string());
                return out;
            }
            self.advance();
            if ch == '\\' {
                if let Some(esc) = self.peek_char() {
                    self.advance();
                    match esc {
                        '"' => out.push('"'),
                        '\'' => out.push('\''),
                        '\\' => out.push('\\'),
                        'n' => out.push('\n'),
                        't' => out.push('\t'),
                        'r' => {}
                        other => {
                            out.push('\\');
                            out.push(other);
                        }
                    }
                    continue;
                }
            }
            if ch == quote_ch {
                return out;
            }
            out.push(ch);
        }
        warnings.push("Unclosed string literal at end of file — auto-closed".to_string());
        out
    }

    fn consume_parens_map_lossy(&mut self, warnings: &mut Vec<String>) -> HashMap<String, String> {
        if self.peek_char() == Some('(') {
            self.advance();
        }
        let mut map = HashMap::new();
        loop {
            self.skip_ws_and_comments();
            if self.is_eof() {
                warnings.push("Unclosed '(' attribute list at end of file — auto-closed".to_string());
                break;
            }
            if self.peek_char() == Some(')') {
                self.advance();
                break;
            }
            if self.peek_char() == Some('{') || self.peek_char() == Some('}') {
                warnings.push("Unclosed '(' attribute list before block brace — auto-closed".to_string());
                break;
            }
            let step_start = self.pos;
            let Ok(key) = self.consume_identifier() else {
                // Skip invalid character inside `(...)` up to `,`, `)`, `{`, or `\n`
                warnings.push(format!(
                    "Skipped invalid attribute token inside '(...)' near byte {}",
                    self.pos
                ));
                while let Some(ch) = self.peek_char() {
                    if ch == ',' {
                        self.advance();
                        break;
                    }
                    if ch == ')' || ch == '{' || ch == '}' || ch == '\n' {
                        break;
                    }
                    self.advance();
                }
                if self.pos <= step_start && !self.is_eof() {
                    self.advance();
                }
                continue;
            };
            self.skip_ws_and_comments();
            if self.peek_char() == Some(':') || self.peek_char() == Some('=') {
                self.advance();
                self.skip_ws_and_comments();
                let mut val = String::new();
                let mut depth = 0;
                let mut in_quotes = false;
                while let Some(ch) = self.peek_char() {
                    if ch == '\\' && in_quotes {
                        self.advance();
                        if let Some(esc) = self.peek_char() {
                            val.push(esc);
                            self.advance();
                        }
                        continue;
                    }
                    if ch == '"' {
                        in_quotes = !in_quotes;
                        val.push(ch);
                        self.advance();
                        continue;
                    }
                    if in_quotes && (ch == '\n' || ch == '\r') {
                        warnings.push(
                            "Unclosed quote in attribute value — auto-closed at end of line"
                                .to_string(),
                        );
                        break;
                    }
                    if !in_quotes {
                        if ch == '(' {
                            depth += 1;
                        } else if ch == ')' {
                            if depth == 0 {
                                break;
                            }
                            depth -= 1;
                        } else if ch == ',' && depth == 0 {
                            self.advance();
                            break;
                        } else if (ch == '{' || ch == '}') && depth == 0 {
                            break;
                        } else if (ch == '\n' || ch == '\r') && depth == 0 && !val.trim().is_empty()
                        {
                            break;
                        }
                    }
                    val.push(ch);
                    self.advance();
                }
                let trimmed = val.trim();
                let clean_val = if let Some(inner) =
                    trimmed.strip_prefix('"').and_then(|s| s.strip_suffix('"'))
                {
                    if !inner.contains('"') {
                        inner.to_string()
                    } else {
                        trimmed.replace('"', "")
                    }
                } else {
                    trimmed.replace('"', "")
                };
                map.insert(key, clean_val);
            } else {
                map.insert(key, "true".to_string());
                if self.peek_char() == Some(',') {
                    self.advance();
                }
            }
            if self.pos <= step_start && !self.is_eof() {
                self.advance();
            }
        }
        map
    }
    pub fn parse_fragment(&mut self) -> Result<Vec<SmlNode>, String> {
        if self.input.starts_with('\u{feff}') {
            self.pos += '\u{feff}'.len_utf8();
        }
        let mut nodes = Vec::new();
        loop {
            self.skip_ws_and_comments();
            if self.is_eof() {
                break;
            }
            nodes.push(self.parse_node()?);
        }
        if nodes.is_empty() {
            return Err("Empty SML snippet".into());
        }
        Ok(nodes)
    }

    fn parse_node(&mut self) -> Result<SmlNode, String> {
        self.skip_ws_and_comments();
        let kind = self.consume_identifier()?;
        self.skip_ws_and_comments();

        let title = if matches!(self.peek_char(), Some('"' | '\'')) {
            Some(self.consume_quoted_string()?)
        } else {
            None
        };
        self.skip_ws_and_comments();

        let attrs = if self.peek_char() == Some('(') {
            self.consume_parens_map()?
        } else {
            HashMap::new()
        };
        self.skip_ws_and_comments();

        let mut node = SmlNode {
            kind,
            title,
            attrs,
            ..Default::default()
        };

        if self.peek_char() == Some('{') {
            self.advance();
            loop {
                self.skip_ws_and_comments();
                if self.is_eof() {
                    return Err(format!("Unclosed '{{' in block '{}'", node.kind));
                }
                if self.peek_char() == Some('}') {
                    self.advance();
                    break;
                }

                if matches!(self.peek_char(), Some('"' | '\'')) {
                    let txt = self.consume_quoted_string()?;
                    node.body_text.push(txt.clone());
                    node.items.push(SmlContentItem::Text(txt));
                    continue;
                }

                let saved_pos = self.pos;
                let ident = self.consume_identifier()?;
                self.skip_ws_and_comments();

                if self.peek_char() == Some(':') {
                    self.advance();
                    let val = self.consume_property_value();
                    node.props.insert(ident, val);
                } else {
                    self.pos = saved_pos;
                    let child = self.parse_node()?;
                    node.items.push(SmlContentItem::Child(child.clone()));
                    node.children.push(child);
                }
            }
        }

        Ok(node)
    }

    fn skip_ws_and_comments(&mut self) {
        while !self.is_eof() {
            let rest = &self.input[self.pos..];
            if rest.starts_with("//") {
                if let Some(nl) = rest.find('\n') {
                    self.pos += nl + 1;
                } else {
                    self.pos = self.input.len();
                }
            } else if rest.starts_with("/*") {
                if let Some(end) = rest.find("*/") {
                    self.pos += end + 2;
                } else {
                    self.pos = self.input.len();
                }
            } else if let Some(ch) = self.peek_char() {
                if ch.is_whitespace() || ch == ',' || ch == ';' || ch == '\u{feff}' {
                    self.pos += ch.len_utf8();
                } else {
                    break;
                }
            }
        }
    }

    fn consume_identifier(&mut self) -> Result<String, String> {
        let start = self.pos;
        while let Some(ch) = self.peek_char() {
            if ch.is_alphanumeric() || ch == '_' || ch == '@' || ch == '-' || ch == '.' {
                self.pos += ch.len_utf8();
            } else {
                break;
            }
        }
        if self.pos == start {
            let snippet: String = self.input[self.pos..].chars().take(24).collect();
            Err(format!(
                "Expected identifier near byte {} ('{}')",
                self.pos, snippet
            ))
        } else {
            Ok(self.input[start..self.pos].to_string())
        }
    }

    fn consume_quoted_string(&mut self) -> Result<String, String> {
        let Some(quote_ch) = self.peek_char().filter(|c| *c == '"' || *c == '\'') else {
            return Err("Expected '\"'".into());
        };
        self.advance();
        let mut out = String::new();
        while let Some(ch) = self.peek_char() {
            self.advance();
            if ch == '\\' {
                if let Some(esc) = self.peek_char() {
                    self.advance();
                    match esc {
                        '"' => out.push('"'),
                        '\'' => out.push('\''),
                        '\\' => out.push('\\'),
                        'n' => out.push('\n'),
                        't' => out.push('\t'),
                        'r' => {}
                        other => {
                            out.push('\\');
                            out.push(other);
                        }
                    }
                    continue;
                }
            }
            if ch == quote_ch {
                return Ok(out);
            }
            out.push(ch);
        }
        Err("Unclosed string literal".into())
    }

    fn consume_parens_map(&mut self) -> Result<HashMap<String, String>, String> {
        self.advance();
        let mut map = HashMap::new();
        loop {
            self.skip_ws_and_comments();
            if self.is_eof() {
                return Err("Unclosed '(' in attribute list".into());
            }
            if self.peek_char() == Some(')') {
                self.advance();
                break;
            }
            if self.peek_char() == Some('{') || self.peek_char() == Some('}') {
                return Err("Unclosed '(' before block brace".into());
            }
            let key = self.consume_identifier()?;
            self.skip_ws_and_comments();
            if self.peek_char() == Some(':') || self.peek_char() == Some('=') {
                self.advance();
                self.skip_ws_and_comments();
                let mut val = String::new();
                let mut depth = 0;
                let mut in_quotes = false;
                while let Some(ch) = self.peek_char() {
                    if ch == '\\' && in_quotes {
                        self.advance();
                        if let Some(esc) = self.peek_char() {
                            val.push(esc);
                            self.advance();
                        }
                        continue;
                    }
                    if ch == '"' {
                        in_quotes = !in_quotes;
                        val.push(ch);
                        self.advance();
                        continue;
                    }
                    if !in_quotes {
                        if ch == '(' {
                            depth += 1;
                        } else if ch == ')' {
                            if depth == 0 {
                                break;
                            }
                            depth -= 1;
                        } else if ch == ',' && depth == 0 {
                            self.advance();
                            break;
                        } else if (ch == '{' || ch == '}') && depth == 0 {
                            return Err("Unclosed '(' in attribute list before brace".into());
                        }
                    }
                    val.push(ch);
                    self.advance();
                }
                if in_quotes {
                    return Err("Unclosed string literal inside '(' attribute list".into());
                }
                let trimmed = val.trim();
                let clean_val = if let Some(inner) =
                    trimmed.strip_prefix('"').and_then(|s| s.strip_suffix('"'))
                {
                    if !inner.contains('"') {
                        inner.to_string()
                    } else {
                        trimmed.replace('"', "")
                    }
                } else {
                    trimmed.replace('"', "")
                };
                map.insert(key, clean_val);
            } else {
                // Boolean flag attribute such as `(open, checked, controls)`
                map.insert(key, "true".to_string());
                if self.peek_char() == Some(',') {
                    self.advance();
                }
            }
        }
        Ok(map)
    }

    fn consume_property_value(&mut self) -> String {
        while let Some(ch) = self.peek_char() {
            if ch == ' ' || ch == '\t' {
                self.advance();
            } else {
                break;
            }
        }

        let mut out = String::new();
        let mut paren_depth: i32 = 0;
        let mut in_quotes = false;

        while let Some(ch) = self.peek_char() {
            if ch == '\\' && in_quotes {
                self.advance();
                if let Some(esc) = self.peek_char() {
                    out.push(esc);
                    self.advance();
                }
                continue;
            }
            if ch == '"' {
                in_quotes = !in_quotes;
                out.push(ch);
                self.advance();
                continue;
            }
            if !in_quotes {
                if ch == '(' {
                    paren_depth += 1;
                } else if ch == ')' {
                    paren_depth = (paren_depth - 1).max(0);
                }
                if (ch == '\n' || ch == '\r' || ch == '}') && paren_depth == 0 {
                    break;
                }
                if self.input[self.pos..].starts_with("//") && paren_depth == 0 {
                    break;
                }
            }
            out.push(ch);
            self.advance();
        }
        let trimmed = out.trim();
        if let Some(inner) = trimmed.strip_prefix('"').and_then(|s| s.strip_suffix('"')) {
            if !inner.contains('"') {
                return inner.to_string();
            }
        }
        trimmed.replace('"', "")
    }

    fn peek_char(&self) -> Option<char> {
        self.input[self.pos..].chars().next()
    }

    fn advance(&mut self) {
        if let Some(ch) = self.peek_char() {
            self.pos += ch.len_utf8();
        }
    }

    fn is_eof(&self) -> bool {
        self.pos >= self.input.len()
    }
}

const ATTR_PRIORITY: &[&str] = &[
    "version",
    "author",
    "hide_author",
    "hide_theme_icon",
    "hide_title_banner",
    "columns",
    "gap",
    "span",
    "position",
    "align",
    "wrap",
    "min_height",
    "max_width",
    "width",
    "height",
    "item_width",
    "item_height",
    "pic_scale",
    "ratio",
    "aspect_ratio",
    "fit",
    "radius",
    "size",
    "char_size",
    "indent",
    "weight",
    "italic",
    "underline",
    "bullets",
    "level",
    "font",
    "color",
    "link_color",
    "background",
    "border_color",
    "hover_background",
    "hover_color",
    "mode",
    "duration",
    "interval",
    "slide_time",
    "transition",
    "bpm",
    "src",
    "src2",
    "src3",
    "src4",
    "src5",
    "src6",
    "images",
    "slides",
    "href",
    "to",
    "subject",
    "driver",
    "database",
    "alt",
    "variant",
    "badge",
    "active",
    "offset_x",
    "offset_y",
    "visible_if",
    "open_if",
];

const PROP_PRIORITY: &[&str] = &[
    "layout",
    "mode",
    "hide_author",
    "hide_theme_icon",
    "background",
    "surface",
    "accent",
    "link_color",
    "border",
    "text_primary",
    "text_muted",
    "font_heading",
    "font_body",
    "font_mono",
    "font_display",
    "font_size",
    "heading_size",
    "subheading_size",
    "avatar",
    "headline",
    "status",
    "visualizer",
    "src",
    "before",
    "after",
    "href",
    "target",
    "to",
    "subject",
    "body",
    "driver",
    "database",
    "query",
    "fit",
    "position",
    "indent",
    "bullets",
    "caption",
    "notes",
    "volume",
    "action",
    "set",
    "align",
    "wrap",
    "min_height",
    "font",
    "color",
    "hover_background",
    "hover_color",
];

/// Represents a segment of body text or heading text that may contain inline links (`[label](href)`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InlineTextSegment {
    Plain {
        text: String,
        raw_start: usize,
        raw_end: usize,
    },
    Link {
        label: String,
        href: String,
        raw_start: usize,
        raw_end: usize,
    },
}

/// Parses inline markdown-style `[label](href)` links embedded inside any SML text paragraph or heading.
pub fn parse_inline_links(text: &str) -> Vec<InlineTextSegment> {
    let mut segments = Vec::new();
    let bytes = text.as_bytes();
    let len = bytes.len();
    let mut plain_start = 0usize;
    let mut i = 0usize;

    while i < len {
        if bytes[i] == b'[' {
            // Find matching `]` followed immediately by `(href)`
            let mut close_bracket = None;
            let mut j = i + 1;
            while j < len {
                if bytes[j] == b'[' || bytes[j] == b'\n' {
                    break;
                }
                if bytes[j] == b']' {
                    close_bracket = Some(j);
                    break;
                }
                j += 1;
            }
            if let Some(cb) = close_bracket {
                if cb > i + 1 && cb + 1 < len && bytes[cb + 1] == b'(' {
                    let mut close_paren = None;
                    let mut k = cb + 2;
                    while k < len {
                        if bytes[k] == b'\n' {
                            break;
                        }
                        if bytes[k] == b')' {
                            close_paren = Some(k);
                            break;
                        }
                        k += 1;
                    }
                    if let Some(cp) = close_paren {
                        let label = &text[i + 1..cb];
                        let href = text[cb + 2..cp].trim();
                        if !label.trim().is_empty() && !href.is_empty() {
                            if i > plain_start {
                                segments.push(InlineTextSegment::Plain {
                                    text: text[plain_start..i].to_string(),
                                    raw_start: plain_start,
                                    raw_end: i,
                                });
                            }
                            segments.push(InlineTextSegment::Link {
                                label: label.to_string(),
                                href: href.to_string(),
                                raw_start: i,
                                raw_end: cp + 1,
                            });
                            i = cp + 1;
                            plain_start = i;
                            continue;
                        }
                    }
                }
            }
        }
        let ch_len = text[i..].chars().next().map(|c| c.len_utf8()).unwrap_or(1);
        i += ch_len;
    }

    if plain_start < len || segments.is_empty() {
        segments.push(InlineTextSegment::Plain {
            text: text[plain_start..].to_string(),
            raw_start: plain_start,
            raw_end: len,
        });
    }

    segments
}

pub fn has_inline_links(text: &str) -> bool {
    parse_inline_links(text)
        .iter()
        .any(|s| matches!(s, InlineTextSegment::Link { .. }))
}

/// A styled inline text run parsed from SML text (supports per-word bold, italic,
/// underline, subscript, superscript, color, font family, font size, and `[label](href)` links).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct InlineRichRun {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub subscript: bool,
    pub superscript: bool,
    pub color: Option<String>,
    pub font: Option<String>,
    pub size: Option<f32>,
    pub href: Option<String>,
}

/// Returns true if `text` contains any inline rich-text tag (`[b]`, `[i]`, `[u]`,
/// `[sub]`, `[sup]`, `[color=...]`, `[size=...]`, `[font=...]`, or HTML `<b>`/`<i>`/`<u>`/`<sub>`/`<sup>`).
pub fn has_inline_rich_markup(text: &str) -> bool {
    text.contains("[b]")
        || text.contains("[i]")
        || text.contains("[u]")
        || text.contains("[sub]")
        || text.contains("[sup]")
        || text.contains("[color=")
        || text.contains("[size=")
        || text.contains("[font=")
        || text.contains("<b>")
        || text.contains("<i>")
        || text.contains("<u>")
        || text.contains("<sub>")
        || text.contains("<sup>")
}

/// Parses inline rich-text tags and `[label](href)` links into flat styled `InlineRichRun`s.
/// Supports `[b]...[/b]`, `[i]...[/i]`, `[u]...[/u]`, `[sub]...[/sub]`, `[sup]...[/sup]`,
/// `[color=#rrggbb]...[/color]`, `[size=24]...[/size]`, `[font=georgia]...[/font]`,
/// HTML equivalents `<b>`, `<i>`, `<u>`, `<sub>`, `<sup>`, and nested combinations.
pub fn parse_inline_rich_text(text: &str) -> Vec<InlineRichRun> {
    #[derive(Clone, Default)]
    struct StyleFrame {
        bold: bool,
        italic: bool,
        underline: bool,
        subscript: bool,
        superscript: bool,
        color: Option<String>,
        font: Option<String>,
        size: Option<f32>,
        tag: String,
    }

    fn current_run(stack: &[StyleFrame], s: String, href: Option<String>) -> InlineRichRun {
        let mut r = InlineRichRun {
            text: s,
            href,
            ..Default::default()
        };
        for f in stack {
            if f.bold { r.bold = true; }
            if f.italic { r.italic = true; }
            if f.underline { r.underline = true; }
            if f.subscript { r.subscript = true; }
            if f.superscript { r.superscript = true; }
            if let Some(c) = &f.color { r.color = Some(c.clone()); }
            if let Some(fnm) = &f.font { r.font = Some(fnm.clone()); }
            if let Some(sz) = f.size { r.size = Some(sz); }
        }
        r
    }

    fn try_parse_tag(s: &str, open_ch: u8, close_ch: u8) -> Option<(usize, bool, String, Option<String>)> {
        let bytes = s.as_bytes();
        if bytes.first().copied() != Some(open_ch) {
            return None;
        }
        let close_idx = bytes[1..].iter().position(|&b| b == close_ch || b == b'\n')? + 1;
        if bytes[close_idx] != close_ch {
            return None;
        }
        let inner = s[1..close_idx].trim();
        if inner.is_empty() {
            return None;
        }
        if let Some(rest) = inner.strip_prefix('/') {
            let name = rest.trim().to_ascii_lowercase();
            if matches!(
                name.as_str(),
                "b" | "strong" | "i" | "em" | "u" | "sub" | "sup" | "color" | "size" | "font"
            ) {
                return Some((close_idx + 1, true, name, None));
            }
            return None;
        }
        let (name_raw, val_opt) = if let Some((k, v)) = inner.split_once('=') {
            (k.trim(), Some(v.trim().trim_matches('"').trim_matches('\'').to_string()))
        } else {
            (inner, None)
        };
        let name = name_raw.to_ascii_lowercase();
        let valid = match name.as_str() {
            "b" | "strong" | "i" | "em" | "u" | "sub" | "sup" => val_opt.is_none(),
            "color" | "size" | "font" => val_opt.as_ref().map(|v| !v.is_empty()).unwrap_or(false),
            _ => false,
        };
        if valid {
            Some((close_idx + 1, false, name, val_opt))
        } else {
            None
        }
    }

    let mut runs: Vec<InlineRichRun> = Vec::new();
    let mut stack: Vec<StyleFrame> = Vec::new();

    for seg in parse_inline_links(text) {
        match seg {
            InlineTextSegment::Link { label, href, .. } => {
                if !label.is_empty() {
                    runs.push(current_run(&stack, label, Some(href)));
                }
            }
            InlineTextSegment::Plain { text: chunk, .. } => {
                let mut i = 0usize;
                let mut buf = String::new();
                while i < chunk.len() {
                    let rest = &chunk[i..];
                    let tag_hit = try_parse_tag(rest, b'[', b']')
                        .or_else(|| try_parse_tag(rest, b'<', b'>'));
                    if let Some((consumed, is_close, name, val_opt)) = tag_hit {
                        if !buf.is_empty() {
                            runs.push(current_run(&stack, std::mem::take(&mut buf), None));
                        }
                        if is_close {
                            let norm = match name.as_str() {
                                "strong" => "b",
                                "em" => "i",
                                other => other,
                            };
                            if let Some(pos) = stack.iter().rposition(|f| f.tag == norm) {
                                stack.remove(pos);
                            }
                        } else {
                            let mut f = StyleFrame::default();
                            match name.as_str() {
                                "b" | "strong" => {
                                    f.bold = true;
                                    f.tag = "b".into();
                                }
                                "i" | "em" => {
                                    f.italic = true;
                                    f.tag = "i".into();
                                }
                                "u" => {
                                    f.underline = true;
                                    f.tag = "u".into();
                                }
                                "sub" => {
                                    f.subscript = true;
                                    f.tag = "sub".into();
                                }
                                "sup" => {
                                    f.superscript = true;
                                    f.tag = "sup".into();
                                }
                                "color" => {
                                    f.color = val_opt;
                                    f.tag = "color".into();
                                }
                                "font" => {
                                    f.font = val_opt;
                                    f.tag = "font".into();
                                }
                                "size" => {
                                    if let Some(v) = val_opt {
                                        let num_s = v.trim_end_matches("px").trim_end_matches("pt").trim();
                                        if let Ok(px) = num_s.parse::<f32>() {
                                            f.size = Some(px.clamp(8.0, 96.0));
                                        }
                                    }
                                    f.tag = "size".into();
                                }
                                _ => {}
                            }
                            stack.push(f);
                        }
                        i += consumed;
                        continue;
                    }
                    let ch = rest.chars().next().unwrap();
                    buf.push(ch);
                    i += ch.len_utf8();
                }
                if !buf.is_empty() {
                    runs.push(current_run(&stack, buf, None));
                }
            }
        }
    }

    if runs.is_empty() {
        runs.push(InlineRichRun::default());
    }
    runs
}

/// Wraps the selected character range `char_start..char_end` inside `buf` with an inline tag
/// such as `[b]...[/b]`, `[sub]...[/sub]`, `[color=#f43f5e]...[/color]`, etc.
/// If the exact selection is already wrapped by the same open/close tag (for toggle tags like `b`/`i`/`u`/`sub`/`sup`),
/// it unwraps it cleanly!
pub fn wrap_char_range_with_inline_tag(
    buf: &str,
    char_start: usize,
    char_end: usize,
    open_tag: &str,
    close_tag: &str,
) -> Option<(String, usize, usize)> {
    let a = char_start.min(char_end);
    let b = char_start.max(char_end);
    if a == b {
        return None;
    }
    let ba = char_to_byte_idx_in_str(buf, a);
    let bb = char_to_byte_idx_in_str(buf, b);
    if ba >= bb || bb > buf.len() {
        return None;
    }
    let before = &buf[..ba];
    let selected = &buf[ba..bb];
    let after = &buf[bb..];

    // Toggle off if selection is already wrapped by exact open_tag/close_tag
    if before.ends_with(open_tag) && after.starts_with(close_tag) {
        let new_before = &before[..before.len() - open_tag.len()];
        let new_after = &after[close_tag.len()..];
        let mut out = String::with_capacity(buf.len());
        out.push_str(new_before);
        out.push_str(selected);
        out.push_str(new_after);
        let na = new_before.chars().count();
        let nb = na + selected.chars().count();
        return Some((out, na, nb));
    }

    let mut out = String::with_capacity(buf.len() + open_tag.len() + close_tag.len());
    out.push_str(before);
    out.push_str(open_tag);
    out.push_str(selected);
    out.push_str(close_tag);
    out.push_str(after);
    let na = a + open_tag.chars().count();
    let nb = na + selected.chars().count();
    Some((out, na, nb))
}

/// Wraps `char_start..char_end` with `[tag_name=value]...[/tag_name]`, or replaces the value
/// in-place if the exact selection is already wrapped by `[tag_name=...]` / `[/tag_name]`.
pub fn wrap_or_replace_param_inline_tag(
    buf: &str,
    char_start: usize,
    char_end: usize,
    tag_name: &str,
    value: &str,
) -> Option<(String, usize, usize)> {
    let a = char_start.min(char_end);
    let b = char_start.max(char_end);
    if a == b {
        return None;
    }
    let ba = char_to_byte_idx_in_str(buf, a);
    let bb = char_to_byte_idx_in_str(buf, b);
    if ba >= bb || bb > buf.len() {
        return None;
    }
    let before = &buf[..ba];
    let selected = &buf[ba..bb];
    let after = &buf[bb..];
    let open_prefix = format!("[{}=", tag_name);
    let open_new = format!("[{}={}]", tag_name, value);
    let close_tag = format!("[/{}]", tag_name);

    // If selection is already wrapped by `[tag_name=...]` ... `[/tag_name]`, replace the value in-place!
    if before.ends_with(']') && after.starts_with(&close_tag) {
        if let Some(open_pos) = before.rfind(&open_prefix) {
            if !before[open_pos..before.len() - 1].contains(']') {
                let prefix_before = &before[..open_pos];
                let mut out = String::with_capacity(buf.len() + open_new.len());
                out.push_str(prefix_before);
                out.push_str(&open_new);
                out.push_str(selected);
                out.push_str(after);
                let na = prefix_before.chars().count() + open_new.chars().count();
                let nb = na + selected.chars().count();
                return Some((out, na, nb));
            }
        }
    }

    wrap_char_range_with_inline_tag(buf, a, b, &open_new, &close_tag)
}

fn char_to_byte_idx_in_str(s: &str, char_idx: usize) -> usize {
    s.char_indices()
        .nth(char_idx)
        .map(|(b, _)| b)
        .unwrap_or(s.len())
}

fn byte_to_char_idx_in_str(s: &str, byte_idx: usize) -> usize {
    s[..byte_idx.min(s.len())].chars().count()
}

/// Finds an existing inline link `[label](href)` overlapping character range `char_start..char_end`.
pub fn find_inline_link_at_char_range(
    buf: &str,
    char_start: usize,
    char_end: usize,
) -> Option<(String, String, usize, usize)> {
    let ba = char_to_byte_idx_in_str(buf, char_start.min(char_end));
    let bb = char_to_byte_idx_in_str(buf, char_start.max(char_end));
    for seg in parse_inline_links(buf) {
        if let InlineTextSegment::Link {
            label,
            href,
            raw_start,
            raw_end,
        } = seg
        {
            let overlaps = if ba == bb {
                ba >= raw_start && ba <= raw_end
            } else {
                ba < raw_end && bb > raw_start
            };
            if overlaps {
                return Some((label, href, raw_start, raw_end));
            }
        }
    }
    None
}

/// Wraps the selected word/phrase (or updates an existing inline link) at `char_start..char_end`
/// with `[selected_text](href)`. If `char_start == char_end` (no highlight), links the word under the cursor
/// or the entire line/heading if non-empty.
pub fn apply_inline_link_to_char_range(
    buf: &str,
    char_start: usize,
    char_end: usize,
    href: &str,
) -> (String, usize, usize) {
    let clean_href = href.trim();
    if clean_href.is_empty() {
        let unwrapped = remove_inline_link_at_char_range(buf, char_start, char_end);
        let c_len = unwrapped.chars().count();
        return (unwrapped, 0, c_len);
    }

    // 1. If the selection overlaps an existing `[label](old_href)`, update its URL in place!
    if let Some((label, _old_href, raw_start, raw_end)) =
        find_inline_link_at_char_range(buf, char_start, char_end)
    {
        let replacement = format!("[{}]({})", label, clean_href);
        let mut out = String::with_capacity(buf.len() + replacement.len());
        out.push_str(&buf[..raw_start]);
        let new_start_c = out.chars().count();
        out.push_str(&replacement);
        let new_end_c = out.chars().count();
        out.push_str(&buf[raw_end..]);
        return (out, new_start_c, new_end_c);
    }

    let total_chars = buf.chars().count();
    let (mut ca, mut cb) = (
        char_start.min(char_end).min(total_chars),
        char_start.max(char_end).min(total_chars),
    );

    // 2. If no characters were highlighted, expand to the word at the cursor (or the whole heading/text if single-line)
    if ca == cb {
        if total_chars == 0 {
            let inserted = format!("[Link]({})", clean_href);
            let end_c = inserted.chars().count();
            return (inserted, 0, end_c);
        }
        let chars: Vec<char> = buf.chars().collect();
        let mut w_start = ca;
        let mut w_end = ca;
        while w_start > 0 && !chars[w_start - 1].is_whitespace() {
            w_start -= 1;
        }
        while w_end < chars.len() && !chars[w_end].is_whitespace() {
            w_end += 1;
        }
        if w_end > w_start {
            ca = w_start;
            cb = w_end;
        } else {
            ca = 0;
            cb = total_chars;
        }
    }

    let ba = char_to_byte_idx_in_str(buf, ca);
    let bb = char_to_byte_idx_in_str(buf, cb);
    let selected_slice = &buf[ba..bb];
    let replacement = format!("[{}]({})", selected_slice, clean_href);
    let mut out = String::with_capacity(buf.len() + clean_href.len() + 4);
    out.push_str(&buf[..ba]);
    let new_start_c = byte_to_char_idx_in_str(&out, out.len());
    out.push_str(&replacement);
    let new_end_c = byte_to_char_idx_in_str(&out, out.len());
    out.push_str(&buf[bb..]);
    (out, new_start_c, new_end_c)
}

/// Removes an inline `[label](href)` link overlapping `char_start..char_end`, restoring plain `label`.
pub fn remove_inline_link_at_char_range(buf: &str, char_start: usize, char_end: usize) -> String {
    if let Some((label, _href, raw_start, raw_end)) =
        find_inline_link_at_char_range(buf, char_start, char_end)
    {
        let mut out = String::with_capacity(buf.len());
        out.push_str(&buf[..raw_start]);
        out.push_str(&label);
        out.push_str(&buf[raw_end..]);
        return out;
    }
    buf.to_string()
}

fn ordered_keys<'a>(map: &'a HashMap<String, String>, priority: &[&str]) -> Vec<&'a str> {
    let mut keys: Vec<&'a str> = map.keys().map(|s| s.as_str()).collect();
    keys.sort_by(|a, b| {
        let pa = priority.iter().position(|p| p == a);
        let pb = priority.iter().position(|p| p == b);
        match (pa, pb) {
            (Some(ia), Some(ib)) => ia.cmp(&ib),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => a.cmp(b),
        }
    });
    keys
}

pub fn escape_sml_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => {}
            other => out.push(other),
        }
    }
    out
}

fn is_bare_sml_token(key: &str, v: &str) -> bool {
    if v.is_empty() {
        return false;
    }
    // Always quote human-facing text, version strings, durations, URLs, and paths
    if matches!(
        key,
        "version"
            | "author"
            | "duration"
            | "headline"
            | "status"
            | "caption"
            | "notes"
            | "src"
            | "src2"
            | "src3"
            | "src4"
            | "src5"
            | "src6"
            | "src7"
            | "src8"
            | "images"
            | "slides"
            | "before"
            | "after"
            | "href"
            | "to"
            | "subject"
            | "body"
            | "database"
            | "query"
            | "avatar"
            | "alt"
            | "title"
            | "placeholder"
            | "value"
            | "label"
            | "filename"
            | "active_tab"
    ) {
        return false;
    }
    // Allow rgba(...) / rgb(...)
    if (v.starts_with("rgba(") || v.starts_with("rgb(")) && v.ends_with(')') && !v.contains('"') {
        return true;
    }
    // Allow hex colors `#090b10` or `#090b10cc`
    if let Some(hex) = v.strip_prefix('#') {
        if (hex.len() == 3 || hex.len() == 4 || hex.len() == 6 || hex.len() == 8)
            && hex.chars().all(|c| c.is_ascii_hexdigit())
        {
            return true;
        }
    }
    // Allow numbers & px/% units (`12`, `16px`, `0.15`, `220px`)
    let unit_trimmed = v.trim_end_matches("px").trim_end_matches('%');
    if !unit_trimmed.is_empty() && unit_trimmed.parse::<f64>().is_ok() {
        return true;
    }
    // Allow simple bare identifiers (`dark`, `light`, `true`, `false`, `center`, `set_stage`, `system-ui`)
    v.chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

fn format_single_condition(clause: &str) -> String {
    let trimmed = clause.trim();
    if let Some((lhs, rhs)) = trimmed.split_once("==") {
        return format!(
            "{} == \"{}\"",
            lhs.trim(),
            escape_sml_string(rhs.trim().trim_matches('"'))
        );
    }
    if let Some((lhs, rhs)) = trimmed.split_once("!=") {
        return format!(
            "{} != \"{}\"",
            lhs.trim(),
            escape_sml_string(rhs.trim().trim_matches('"'))
        );
    }
    trimmed.to_string()
}

fn format_sml_value(key: &str, raw_val: &str) -> String {
    let trimmed = raw_val.trim().trim_matches('"');
    if key == "visible_if" || key == "open_if" {
        if trimmed.contains("||") || trimmed.contains("&&") {
            let or_parts: Vec<String> = trimmed
                .split("||")
                .map(|or_seg| {
                    let and_parts: Vec<String> = or_seg
                        .split("&&")
                        .map(format_single_condition)
                        .collect();
                    and_parts.join(" && ")
                })
                .collect();
            return or_parts.join(" || ");
        }
        return format_single_condition(trimmed);
    }
    let unquoted = raw_val
        .strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .unwrap_or_else(|| raw_val.trim_matches('"'));
    if !unquoted.ends_with(' ') && !unquoted.starts_with(' ') && is_bare_sml_token(key, trimmed) {
        trimmed.to_string()
    } else {
        format!("\"{}\"", escape_sml_string(unquoted))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spaces::DEFAULT_SML;

    #[test]
    fn test_ast_roundtrip_serialization_and_mutation() {
        let mut p1 = SmlParser::new(DEFAULT_SML);
        let mut ast = p1.parse_document().expect("DEFAULT_SML should parse");

        // Find grid and stretch first panel span + set align & wrap
        let grid_idx = ast
            .children
            .iter()
            .position(|c| c.kind == "grid")
            .expect("grid exists");
        if let Some(panel) = ast.get_by_path_mut(&[grid_idx, 0]) {
            panel.set_attr_clean("span", "8");
            panel.set_attr_clean("align", "center");
            panel.set_attr_clean("wrap", "true");
        }

        let serialized = ast.to_sml_string();
        let mut p2 = SmlParser::new(&serialized);
        let reparsed = p2
            .parse_document()
            .expect("Serialized SML must parse cleanly");

        let panel2 = reparsed.get_by_path(&[grid_idx, 0]).unwrap();
        assert_eq!(panel2.span(), 8);
        assert_eq!(panel2.raw_prop_clean("align").as_deref(), Some("center"));
        assert!(panel2.bool_prop("wrap", false));
    }

    #[test]
    fn test_gallery_items_deck_tracks_portals_and_open_if_roundtrip() {
        let studio_sml = r#"space "Conservatory" (version: "0.9.0") {
    @state {
        active_tab: "stage"
        credits_open: "false"
    }
    grid (columns: 12, gap: 16px) {
        gallery "Archival Restorations" (span: 12, columns: 2, visible_if: active_tab == "gallery") {
            item "Mixing Console" {
                src: "art/console.jpg"
                caption: "Analog console."
            }
            item "Sleeve Plate" (mode: split_compare) {
                before: "art/raw.jpg"
                after: "art/clean.jpg"
                caption: "A/B comparison."
            }
        }
        deck "Master Deck" (span: 7, visible_if: active_tab == "stage") {
            visualizer: waveform_glow
            track "01. Autumn" (duration: "04:32", bpm: 108) {
                src: "audio/01.flac"
                notes: "Fretless bass"
            }
        }
        portals "Neighbors" (span: 12, columns: 2) {
            portal "Synth Lab" (badge: "Partner") {
                target: "space://synth.lab/index.space"
            }
        }
        dialog "Credits" (open_if: credits_open == "true") {
            "Engineered in Rust."
        }
    }
}"#;
        let mut p1 = SmlParser::new(studio_sml);
        let ast = p1.parse_document().expect("studio_sml should parse");
        let serialized = ast.to_sml_string();
        let mut p2 = SmlParser::new(&serialized);
        let reparsed = p2
            .parse_document()
            .expect("round-trip SML should reparse cleanly");
        let grid = reparsed
            .children
            .iter()
            .find(|c| c.kind == "grid")
            .expect("grid");
        assert_eq!(grid.children.len(), 4);
        assert_eq!(grid.children[0].kind, "gallery");
        assert_eq!(grid.children[0].children.len(), 2);
        assert_eq!(
            grid.children[0].children[1].clean_prop("before").as_deref(),
            Some("art/raw.jpg")
        );
        assert_eq!(
            grid.children[0].children[1].clean_prop("after").as_deref(),
            Some("art/clean.jpg")
        );
        assert_eq!(grid.children[1].kind, "deck");
        assert_eq!(
            grid.children[1].children[0].raw_prop_clean("bpm").as_deref(),
            Some("108")
        );
        assert_eq!(
            grid.children[1].children[0]
                .raw_prop_clean("notes")
                .as_deref(),
            Some("Fretless bass")
        );
        assert_eq!(grid.children[2].kind, "portals");
        assert_eq!(grid.children[3].kind, "dialog");
        assert!(
            serialized.contains("open_if: credits_open == \"true\""),
            "open_if expression must serialize cleanly, got:\n{serialized}"
        );
    }

    #[test]
    fn test_crypgo_showcase_space_parses_strictly() {
        let p = std::path::Path::new(
            "/Users/annesaxon/.gemini/antigravity/scratch/space_browser/media/crypgo_showcase.space",
        );
        if !p.exists() {
            return;
        }
        let src = std::fs::read_to_string(p).expect("read crypgo_showcase.space");
        let mut parser = SmlParser::new(&src);
        let ast = parser
            .parse_document()
            .expect("crypgo_showcase.space must parse cleanly with strict SmlParser");
        assert!(ast.children.len() >= 4);
    }
}
