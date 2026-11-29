use crate::parser::{escape_sml_string, SmlNode, SmlParser};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;
use std::time::Duration;

/// Standardized categories for the SpacePages Directory (`spacelist.space` / `spacelist.html`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DirectoryCategory {
    MusicAndAudio,
    ArtAndGalleries,
    LibrettiAndLiterature,
    CodeAndRust,
    WebringsAndPortals,
}

impl DirectoryCategory {
    pub const ALL: [DirectoryCategory; 5] = [
        DirectoryCategory::MusicAndAudio,
        DirectoryCategory::ArtAndGalleries,
        DirectoryCategory::LibrettiAndLiterature,
        DirectoryCategory::CodeAndRust,
        DirectoryCategory::WebringsAndPortals,
    ];

    pub fn slug(&self) -> &'static str {
        match self {
            Self::MusicAndAudio => "music",
            Self::ArtAndGalleries => "art",
            Self::LibrettiAndLiterature => "literature",
            Self::CodeAndRust => "code",
            Self::WebringsAndPortals => "portals",
        }
    }

    pub fn display_name(&self) -> &'static str {
        match self {
            Self::MusicAndAudio => "Music & Audio",
            Self::ArtAndGalleries => "Fine Art & Photography",
            Self::LibrettiAndLiterature => "Libretti & Literature",
            Self::CodeAndRust => "Rust & Code Labs",
            Self::WebringsAndPortals => "Webrings & Portals",
        }
    }

    pub fn from_raw(raw: &str) -> Self {
        let lower = raw.trim().to_ascii_lowercase();
        if lower.contains("music")
            || lower.contains("audio")
            || lower.contains("synth")
            || lower.contains("flac")
            || lower.contains("choral")
        {
            Self::MusicAndAudio
        } else if lower.contains("art")
            || lower.contains("photo")
            || lower.contains("gallery")
            || lower.contains("galleries")
            || lower.contains("visual")
            || lower.contains("vr180")
        {
            Self::ArtAndGalleries
        } else if lower.contains("librett")
            || lower.contains("literat")
            || lower.contains("poet")
            || lower.contains("lyric")
            || lower.contains("book")
            || lower.contains("prose")
        {
            Self::LibrettiAndLiterature
        } else if lower.contains("code")
            || lower.contains("rust")
            || lower.contains("dsp")
            || lower.contains("dev")
            || lower.contains("spec")
            || lower.contains("sml")
        {
            Self::CodeAndRust
        } else if lower.contains("ring") || lower.contains("portal") || lower.contains("hub") {
            Self::WebringsAndPortals
        } else {
            Self::WebringsAndPortals
        }
    }
}

/// Canonical site record in `registry.sml`, `directory.json`, and `directory.sml`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistryEntry {
    pub id: String,
    pub title: String,
    pub url: String,
    pub space_uri: String,
    pub category: DirectoryCategory,
    pub category_label: String,
    pub author: String,
    pub version: String,
    pub tags: Vec<String>,
    pub description: String,
    pub verified: bool,
    pub peer_portals: Vec<String>,
}

impl RegistryEntry {
    pub fn slug_id(title: &str, url: &str) -> String {
        let src = if !title.trim().is_empty() { title } else { url };
        let mut slug = String::new();
        let mut prev_dash = false;
        for ch in src.chars() {
            if ch.is_ascii_alphanumeric() {
                slug.push(ch.to_ascii_lowercase());
                prev_dash = false;
            } else if !prev_dash && !slug.is_empty() {
                slug.push('-');
                prev_dash = true;
            }
        }
        let clean = slug.trim_matches('-').to_string();
        if clean.is_empty() {
            "space-entry".to_string()
        } else {
            clean
        }
    }

    pub fn tags_csv(&self) -> String {
        self.tags.join(", ")
    }

    /// Serializes this entry as a standard `registry { ... }` block for `registry.sml`.
    pub fn to_registry_sml_block(&self, indent: usize) -> String {
        let pad = " ".repeat(indent);
        let inner = " ".repeat(indent + 4);
        format!(
            "{pad}registry {{\n\
             {inner}title: \"{}\"\n\
             {inner}url: \"{}\"\n\
             {inner}space_uri: \"{}\"\n\
             {inner}category: \"{}\"\n\
             {inner}author: \"{}\"\n\
             {inner}version: \"{}\"\n\
             {inner}tags: \"{}\"\n\
             {inner}description: \"{}\"\n\
             {pad}}}\n",
            escape_sml_string(&self.title),
            escape_sml_string(&self.url),
            escape_sml_string(&self.space_uri),
            escape_sml_string(&self.category_label),
            escape_sml_string(&self.author),
            escape_sml_string(&self.version),
            escape_sml_string(&self.tags_csv()),
            escape_sml_string(&self.description),
        )
    }

    /// Serializes this entry as a reactive SML v0.9 `card` for `spacelist.space` / `directory.sml`.
    pub fn to_directory_card_sml(&self, indent: usize) -> String {
        let pad = " ".repeat(indent);
        let inner = " ".repeat(indent + 4);
        let cat_slug = self.category.slug();
        let nav_href = if !self.space_uri.trim().is_empty() {
            &self.space_uri
        } else {
            &self.url
        };
        format!(
            "{pad}card \"{}\" (span: 4, visible_if: active_category == \"{}\" || active_category == \"all\") {{\n\
             {inner}badge: \"{}\"\n\
             {inner}author: \"{}\"\n\
             {inner}tags: \"{}\"\n\
             {inner}href: \"{}\"\n\
             {inner}p {{ \"{}\" }}\n\
             {pad}}}\n",
            escape_sml_string(&self.title),
            cat_slug,
            escape_sml_string(&self.category_label),
            escape_sml_string(&self.author),
            escape_sml_string(&self.tags_csv()),
            escape_sml_string(nav_href),
            escape_sml_string(&self.description),
        )
    }

    /// Serializes this entry into a clean JSON object string.
    pub fn to_json_object(&self, indent: usize) -> String {
        let pad = " ".repeat(indent);
        let inner = " ".repeat(indent + 2);
        let tags_json: Vec<String> = self
            .tags
            .iter()
            .map(|t| format!("\"{}\"", escape_json_str(t)))
            .collect();
        let peers_json: Vec<String> = self
            .peer_portals
            .iter()
            .map(|p| format!("\"{}\"", escape_json_str(p)))
            .collect();
        format!(
            "{pad}{{\n\
             {inner}\"id\": \"{}\",\n\
             {inner}\"title\": \"{}\",\n\
             {inner}\"url\": \"{}\",\n\
             {inner}\"space_uri\": \"{}\",\n\
             {inner}\"category_slug\": \"{}\",\n\
             {inner}\"category\": \"{}\",\n\
             {inner}\"author\": \"{}\",\n\
             {inner}\"version\": \"{}\",\n\
             {inner}\"tags\": [{}],\n\
             {inner}\"description\": \"{}\",\n\
             {inner}\"verified\": {},\n\
             {inner}\"peer_portals\": [{}]\n\
             {pad}}}",
            escape_json_str(&self.id),
            escape_json_str(&self.title),
            escape_json_str(&self.url),
            escape_json_str(&self.space_uri),
            escape_json_str(self.category.slug()),
            escape_json_str(&self.category_label),
            escape_json_str(&self.author),
            escape_json_str(&self.version),
            tags_json.join(", "),
            escape_json_str(&self.description),
            if self.verified { "true" } else { "false" },
            peers_json.join(", "),
        )
    }
}

pub fn escape_json_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => {}
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            other => out.push(other),
        }
    }
    out
}

fn split_tags(raw: &str) -> Vec<String> {
    raw.split([',', ';'])
        .map(|s| s.trim().trim_matches('"').to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

/// Tokenizes text into normalized lowercase alphanumeric search terms (`len >= 2`).
pub fn tokenize_keywords(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for ch in text.chars() {
        if ch.is_alphanumeric() || ch == '_' || ch == '-' || ch == '.' {
            for lc in ch.to_lowercase() {
                cur.push(lc);
            }
        } else if !cur.is_empty() {
            let trimmed = cur.trim_matches(|c| c == '-' || c == '.' || c == '_');
            if trimmed.len() >= 2 {
                out.push(trimmed.to_string());
                // Also split hyphenated/dotted tokens like `saxon.studio` or `prog-rock`
                for sub in trimmed.split(['-', '.', '_']) {
                    if sub.len() >= 2 && sub != trimmed {
                        out.push(sub.to_string());
                    }
                }
            }
            cur.clear();
        }
    }
    if !cur.is_empty() {
        let trimmed = cur.trim_matches(|c| c == '-' || c == '.' || c == '_');
        if trimmed.len() >= 2 {
            out.push(trimmed.to_string());
            for sub in trimmed.split(['-', '.', '_']) {
                if sub.len() >= 2 && sub != trimmed {
                    out.push(sub.to_string());
                }
            }
        }
    }
    out
}

/// Prefix Trie node for instant autocomplete & prefix search (`"prog"` -> `"progressive"`, `"prog-opera"`).
#[derive(Debug, Default, Clone)]
pub struct KeywordTrieNode {
    children: BTreeMap<char, KeywordTrieNode>,
    entry_indices: BTreeSet<usize>,
}

impl KeywordTrieNode {
    pub fn insert(&mut self, word: &str, entry_idx: usize) {
        let mut node = self;
        for ch in word.chars() {
            node.entry_indices.insert(entry_idx);
            node = node.children.entry(ch).or_default();
        }
        node.entry_indices.insert(entry_idx);
    }

    pub fn lookup_prefix(&self, prefix: &str) -> Vec<usize> {
        let mut node = self;
        for ch in prefix.chars() {
            match node.children.get(&ch) {
                Some(next) => node = next,
                None => return Vec::new(),
            }
        }
        node.entry_indices.iter().copied().collect()
    }
}

/// Phase 2 Inverted Index + Prefix Trie Search Engine for `.space` sites.
#[derive(Debug, Default, Clone)]
pub struct DirectoryIndex {
    pub entries: Vec<RegistryEntry>,
    pub inverted_index: HashMap<String, Vec<usize>>,
    pub prefix_trie: KeywordTrieNode,
}

impl DirectoryIndex {
    pub fn from_entries(entries: Vec<RegistryEntry>) -> Self {
        let mut idx = Self::default();
        for entry in entries {
            idx.add_entry(entry);
        }
        idx
    }

    pub fn add_entry(&mut self, mut entry: RegistryEntry) -> usize {
        if entry.id.trim().is_empty() {
            entry.id = RegistryEntry::slug_id(&entry.title, &entry.url);
        }
        // Deduplicate by normalized URL if re-submitted
        if let Some(existing_pos) = self
            .entries
            .iter()
            .position(|e| !entry.url.is_empty() && e.url.eq_ignore_ascii_case(&entry.url))
        {
            self.entries[existing_pos] = entry;
            self.rebuild_indices();
            return existing_pos;
        }

        let pos = self.entries.len();
        self.index_single_entry(pos, &entry);
        self.entries.push(entry);
        pos
    }

    fn rebuild_indices(&mut self) {
        self.inverted_index.clear();
        self.prefix_trie = KeywordTrieNode::default();
        let snapshot = self.entries.clone();
        for (i, e) in snapshot.iter().enumerate() {
            self.index_single_entry(i, e);
        }
    }

    fn index_single_entry(&mut self, pos: usize, entry: &RegistryEntry) {
        let combined = format!(
            "{} {} {} {} {} {} {} {}",
            entry.title,
            entry.category.slug(),
            entry.category_label,
            entry.author,
            entry.tags_csv(),
            entry.description,
            entry.url,
            entry.space_uri
        );
        let mut unique_tokens = BTreeSet::new();
        for tok in tokenize_keywords(&combined) {
            unique_tokens.insert(tok);
        }
        for tok in unique_tokens {
            self.prefix_trie.insert(&tok, pos);
            self.inverted_index.entry(tok).or_default().push(pos);
        }
    }

    /// Searches the directory by optional category slug (`"all"`, `"music"`, `"art"`, `"literature"`, `"code"`, `"portals"`)
    /// and free-text query using both exact Inverted Index hits and Prefix Trie matching.
    pub fn search(&self, query: &str, category_filter: Option<&str>) -> Vec<&RegistryEntry> {
        let cat_clean = category_filter
            .map(|c| c.trim().to_ascii_lowercase())
            .filter(|c| !c.is_empty() && c != "all");

        let tokens = tokenize_keywords(query);
        let candidate_indices: Vec<usize> = if tokens.is_empty() {
            (0..self.entries.len()).collect()
        } else {
            let mut intersected: Option<BTreeSet<usize>> = None;
            for tok in &tokens {
                let mut matches_for_tok = BTreeSet::new();
                if let Some(exact) = self.inverted_index.get(tok) {
                    matches_for_tok.extend(exact.iter().copied());
                }
                for pref_hit in self.prefix_trie.lookup_prefix(tok) {
                    matches_for_tok.insert(pref_hit);
                }
                // Substring fallback for 2+ char inner fragments
                if matches_for_tok.is_empty() {
                    for (idx, e) in self.entries.iter().enumerate() {
                        let hay = format!(
                            "{} {} {} {} {}",
                            e.title,
                            e.author,
                            e.tags_csv(),
                            e.description,
                            e.url
                        )
                        .to_ascii_lowercase();
                        if hay.contains(tok.as_str()) {
                            matches_for_tok.insert(idx);
                        }
                    }
                }
                intersected = Some(match intersected {
                    None => matches_for_tok,
                    Some(prev) => prev.intersection(&matches_for_tok).copied().collect(),
                });
            }
            intersected.unwrap_or_default().into_iter().collect()
        };

        candidate_indices
            .into_iter()
            .filter_map(|i| self.entries.get(i))
            .filter(|entry| match &cat_clean {
                Some(slug) => entry.category.slug() == slug,
                None => true,
            })
            .collect()
    }

    /// Exports the entire index as a `registry.sml` file containing all `registry { ... }` entries.
    pub fn to_registry_sml_document(&self) -> String {
        let mut out = String::from(
            "space \"SpacePages Decentralized Registry\" (version: \"0.9.0\", author: \"SpacePages Indexer\") {\n\n",
        );
        for entry in &self.entries {
            out.push_str(&entry.to_registry_sml_block(4));
            out.push('\n');
        }
        out.push_str("}\n");
        out
    }

    /// Exports the static `directory.json` payload (ready for any static CDN or `spacelist.html`).
    pub fn to_directory_json(&self) -> String {
        let mut cats_json = Vec::new();
        for cat in DirectoryCategory::ALL {
            let count = self.entries.iter().filter(|e| e.category == cat).count();
            cats_json.push(format!(
                "    {{ \"slug\": \"{}\", \"name\": \"{}\", \"count\": {} }}",
                cat.slug(),
                escape_json_str(cat.display_name()),
                count
            ));
        }

        let entries_json: Vec<String> = self
            .entries
            .iter()
            .map(|e| e.to_json_object(4))
            .collect();

        let mut kw_pairs = Vec::new();
        let mut sorted_kws: Vec<(&String, &Vec<usize>)> = self.inverted_index.iter().collect();
        sorted_kws.sort_by(|a, b| a.0.cmp(b.0));
        for (kw, ids) in sorted_kws {
            let id_list: Vec<String> = ids.iter().map(|i| i.to_string()).collect();
            kw_pairs.push(format!(
                "    \"{}\": [{}]",
                escape_json_str(kw),
                id_list.join(", ")
            ));
        }

        format!(
            "{{\n  \"schema\": \"spacepages.directory/v0.9\",\n  \"portal\": \"spacelist.space\",\n  \"total_sites\": {},\n  \"categories\": [\n{}\n  ],\n  \"entries\": [\n{}\n  ],\n  \"inverted_index\": {{\n{}\n  }}\n}}\n",
            self.entries.len(),
            cats_json.join(",\n"),
            entries_json.join(",\n"),
            kw_pairs.join(",\n")
        )
    }

    /// Exports `directory.sml` (compact SML v0.9 card feed of all indexed sites).
    pub fn to_directory_sml(&self) -> String {
        let mut out = String::from(
            "space \"SpacePages Directory Feed\" (version: \"0.9.0\", author: \"SpacePages Indexer\") {\n    grid (columns: 12, gap: 16px) {\n",
        );
        for entry in &self.entries {
            out.push_str(&entry.to_directory_card_sml(8));
        }
        out.push_str("    }\n}\n");
        out
    }

    /// Compiles the full interactive `spacelist.space` (`yellowpages.space`) SML v0.9 Search Portal!
    pub fn to_spacelist_portal_sml(&self) -> String {
        let mut cards_block = String::new();
        for entry in &self.entries {
            cards_block.push_str(&entry.to_directory_card_sml(8));
            cards_block.push('\n');
        }

        format!(
            r##"space "SpacePages Directory — spacelist.space" (version: "0.9.0", author: "Spatial Web Collective") {{

    registry {{
        title: "SpacePages Directory (spacelist.space)"
        url: "https://spacelist.space/spacelist.space"
        space_uri: "space://spacelist.space"
        category: "Webrings & Portals"
        author: "Spatial Web Collective"
        version: "0.9.0"
        tags: "directory, yellow pages, search, webring, sml, portal"
        description: "Decentralized Yellow Pages, search engine, and community registry for .space and .sml websites."
    }}

    @theme {{
        mode: dark
        background: #080b12
        surface: rgba(18, 24, 38, 0.90)
        accent: #facc15
        border: rgba(250, 204, 21, 0.28)
        text_primary: #f8fafc
        text_muted: #94a3b8
        font_heading: "helvetica"
        font_body: "system-ui"
        font_mono: "consolas / menlo"
        font_display: "impact"
        heading_size: 26.0px
        subheading_size: 16.5px
        font_size: 14.0px
    }}

    @state {{
        search_query: ""
        active_category: "all"
        sub_title: ""
        sub_url: "https://"
        sub_category: "Music & Audio"
        sub_author: ""
        sub_tags: ""
        sub_desc: ""
    }}

    grid (columns: 12, gap: 16px) {{

        // --- PHASE 3.1: HERO SEARCH BAR & CATEGORY FILTER GRID ---
        panel "Spatial Yellow Pages — spacelist.space" (span: 12, align: center, position: center, lock_middle: true, max_width: 980px) {{
            image (
                src: "media/space-pages-directory-banner.jpg",
                alt: "SpacePages Directory",
                radius: 10px
            )
            headline: "The Spatial Web Directory & Decentralized Search Portal"
            status: "Indexing verified .space & .sml creators across Music, Fine Art, Literature, Rust Labs & Peer Webrings"

            p (align: center, size: 14.5px) {{
                "Type any artist, genre, tag, or domain below — or filter by category — to explore native Spatial Markup websites instantly."
            }}

            row (gap: 10px, align: center) {{
                input (type: "search", name: "search_query", width: 520px, placeholder: "Search .space sites, artists, genres, flac, vr180, rust...")
                button "✕ Clear" (set: "search_query=;active_category=all")
            }}

            row (gap: 10px, align: center) {{
                button "📒 All Categories ({total})" (set: "active_category=all", background: "#facc15", color: "#0f172a")
                button "🎵 Music & Audio" (set: "active_category=music")
                button "🖼 Art & Galleries" (set: "active_category=art")
                button "📜 Libretti & Literature" (set: "active_category=literature")
                button "🦀 Code & Rust" (set: "active_category=code")
                button "🪐 Webrings & Portals" (set: "active_category=portals")
            }}
        }}

        // --- PHASE 3.2: DYNAMIC RESULTS GRID (`visible_if` + LIVE `search_query` FILTERING) ---
{cards_block}        // --- PHASE 4.1: COMMUNITY SUBMISSION FORM & REGISTRY SCHEMA ---
        panel "Submit Your .space Site to SpacePages" (span: 7) {{
            headline: "Instant Decentralized Listing (registry.sml)"
            status: "Adds your site live to SpacePages and appends to local registry.sml / community PR queue"

            form (action: "space://spacelist.space/submit", method: "get") {{
                row (gap: 10px) {{
                    input (type: "text", name: "sub_title", width: 260px, placeholder: "Site Title (e.g. Northern Synth Lab)")
                    input (type: "url", name: "sub_url", width: 280px, placeholder: "https://yoursite.org/index.space")
                }}
                row (gap: 10px) {{
                    select (name: "sub_category", label: "Category") {{
                        option "Music & Audio" (value: "Music & Audio")
                        option "Fine Art & Photography" (value: "Fine Art & Photography")
                        option "Libretti & Literature" (value: "Libretti & Literature")
                        option "Rust & Code Labs" (value: "Rust & Code Labs")
                        option "Webrings & Portals" (value: "Webrings & Portals")
                    }}
                    input (type: "text", name: "sub_author", width: 240px, placeholder: "Creator / Studio Name")
                }}
                input (type: "text", name: "sub_tags", width: 540px, placeholder: "Comma-separated tags (e.g. progressive rock, flac, vr180, rust)")
                input (type: "text", name: "sub_desc", width: 540px, placeholder: "One-sentence summary of your .space creation...")
                row (gap: 12px) {{
                    button "➕ Register .space in Directory" (type: "submit", background: "#22c55e", color: "#052e16")
                    email "✉ Submit via Maintainer Email" (to: "registry@spacelist.space", subject: "SpacePages Registry Submission")
                }}
            }}
        }}

        panel "Self-Hostable registry.sml Schema" (span: 5) {{
            headline: "Drop Into Any .space Root File"
            status: "Auto-discovered by the Rust space-directory crawler"
            p (size: 13px) {{
                "Include a registry block inside your root .space document so peer indexers categorize your site without DOM scraping:"
            }}
            code {{
                "registry {{\n  title: \"The Amber Conservatory\"\n  url: \"https://saxon.studio/index.space\"\n  category: \"Music & Audio\"\n  author: \"Michael & Anne Saxon\"\n  tags: \"progressive rock, flac, vr180\"\n  description: \"Concept albums & restorations.\"\n}}"
            }}
        }}

        // --- PHASE 4.2: WEBRING CROSS-POLLINATION (`portals`) ---
        portals "Decentralized Webring Hubs & Regional Peers" (span: 12, columns: 4) {{
            portal "The Amber Conservatory" {{
                target: "space://saxon.studio/index.space"
                badge: "Flagship Music & Art"
            }}
            portal "Anne's Lyric Study" {{
                target: "space://anne.local/index.space"
                badge: "Libretti & Poetry"
            }}
            portal "Prog Opera Guild Ring" {{
                target: "space://prog.ring/hub.space"
                badge: "Theatrical Webring"
            }}
            portal "Rust Audio DSP Lab" {{
                target: "space://dsp.rust/main.space"
                badge: "Code & Synthesizers"
            }}
        }}
    }}
}}
"##,
            total = self.entries.len(),
            cards_block = cards_block
        )
    }
}

/// Extracts all `registry { ... }` blocks from an SML document, OR synthesizes a `RegistryEntry`
/// directly from a creator's `.space` root metadata (`title`, `author`, `version`, `panel`/`deck`/`gallery` summaries, and `portals` peers)!
pub fn extract_entries_from_sml(sml_source: &str, fallback_url: &str) -> Result<Vec<RegistryEntry>, String> {
    let mut parser = SmlParser::new(sml_source);
    let root = parser.parse_document()?;

    let mut peer_portals = Vec::new();
    collect_peer_portals(&root, &mut peer_portals);

    let mut explicit_registries = Vec::new();
    collect_registry_nodes(&root, &mut explicit_registries);

    let root_version = root
        .raw_prop_clean("version")
        .unwrap_or_else(|| "0.9.0".to_string());
    let root_author = root
        .raw_prop_clean("author")
        .unwrap_or_else(|| "Independent Creator".to_string());

    if !explicit_registries.is_empty() {
        let mut results = Vec::with_capacity(explicit_registries.len());
        for reg in explicit_registries {
            let title = reg
                .raw_prop_clean("title")
                .or_else(|| reg.title.clone())
                .or_else(|| root.title.clone())
                .unwrap_or_else(|| "Untitled Space".to_string());
            let url = reg
                .raw_prop_clean("url")
                .or_else(|| reg.raw_prop_clean("href"))
                .unwrap_or_else(|| fallback_url.to_string());
            let space_uri = reg.raw_prop_clean("space_uri").unwrap_or_else(|| {
                if url.starts_with("space://") {
                    url.clone()
                } else if let Some(rest) = url.strip_prefix("https://") {
                    format!("space://{}", rest)
                } else if let Some(rest) = url.strip_prefix("http://") {
                    format!("space://{}", rest)
                } else {
                    url.clone()
                }
            });
            let cat_raw = reg
                .raw_prop_clean("category")
                .unwrap_or_else(|| "Webrings & Portals".to_string());
            let cat = DirectoryCategory::from_raw(&cat_raw);
            let author = reg
                .raw_prop_clean("author")
                .unwrap_or_else(|| root_author.clone());
            let version = reg
                .raw_prop_clean("version")
                .unwrap_or_else(|| root_version.clone());
            let tags = reg
                .raw_prop_clean("tags")
                .map(|t| split_tags(&t))
                .unwrap_or_default();
            let description = reg
                .raw_prop_clean("description")
                .or_else(|| {
                    let p = reg.plain_text();
                    if p.trim().is_empty() {
                        None
                    } else {
                        Some(p)
                    }
                })
                .unwrap_or_else(|| "Registered Spatial Web site.".to_string());

            results.push(RegistryEntry {
                id: RegistryEntry::slug_id(&title, &url),
                title,
                url,
                space_uri,
                category: cat,
                category_label: cat.display_name().to_string(),
                author,
                version,
                tags,
                description,
                verified: true,
                peer_portals: peer_portals.clone(),
            });
        }
        return Ok(results);
    }

    // Fallback: auto-extract site metadata directly from any `.space` root AST!
    let title = root
        .title
        .clone()
        .unwrap_or_else(|| "Untitled Space".to_string());
    let summary = find_first_summary(&root)
        .unwrap_or_else(|| "Native Spatial Markup Language (.space) site.".to_string());
    let inferred_tags = infer_tags_from_ast(&root);
    let cat = DirectoryCategory::from_raw(&format!("{} {}", title, inferred_tags.join(" ")));
    let space_uri = if fallback_url.starts_with("space://") {
        fallback_url.to_string()
    } else if let Some(rest) = fallback_url.strip_prefix("https://") {
        format!("space://{}", rest)
    } else {
        fallback_url.to_string()
    };

    Ok(vec![RegistryEntry {
        id: RegistryEntry::slug_id(&title, fallback_url),
        title,
        url: fallback_url.to_string(),
        space_uri,
        category: cat,
        category_label: cat.display_name().to_string(),
        author: root_author,
        version: root_version,
        tags: inferred_tags,
        description: summary,
        verified: true,
        peer_portals,
    }])
}

fn collect_registry_nodes<'a>(node: &'a SmlNode, out: &mut Vec<&'a SmlNode>) {
    if node.kind == "registry" || node.kind == "@registry" {
        out.push(node);
        return;
    }
    for child in &node.children {
        collect_registry_nodes(child, out);
    }
}

fn collect_peer_portals(node: &SmlNode, out: &mut Vec<String>) {
    if node.kind == "portal" {
        if let Some(target) = node.clean_prop("target").or_else(|| node.clean_prop("href")) {
            if !target.is_empty() && !out.contains(&target) {
                out.push(target);
            }
        }
    }
    for child in &node.children {
        collect_peer_portals(child, out);
    }
}

fn find_first_summary(node: &SmlNode) -> Option<String> {
    if let Some(hl) = node.raw_prop_clean("headline") {
        if !hl.trim().is_empty() {
            return Some(hl);
        }
    }
    if node.kind == "p" {
        let txt = node.plain_text();
        if txt.trim().len() >= 12 {
            return Some(txt.trim().to_string());
        }
    }
    for child in &node.children {
        if let Some(found) = find_first_summary(child) {
            return Some(found);
        }
    }
    None
}

fn infer_tags_from_ast(root: &SmlNode) -> Vec<String> {
    let mut tags = BTreeSet::new();
    tags.insert("sml".to_string());
    fn walk(n: &SmlNode, tags: &mut BTreeSet<String>) {
        match n.kind.as_str() {
            "deck" | "track" | "audio" => {
                tags.insert("audio".to_string());
                tags.insert("music".to_string());
            }
            "gallery" | "picture" | "image" => {
                tags.insert("gallery".to_string());
            }
            "code" => {
                tags.insert("code".to_string());
            }
            "blockquote" => {
                tags.insert("literature".to_string());
            }
            "portals" => {
                tags.insert("webring".to_string());
            }
            _ => {}
        }
        for c in &n.children {
            walk(c, tags);
        }
    }
    walk(root, &mut tags);
    tags.into_iter().collect()
}

/// Phase 2.1: Crawls and validates a `.space` / `.sml` URL (HTTP, HTTPS, `space://`, or local disk path)
/// with strict timeouts (`5s` connect, `8s` read), verifies valid SML structure, and extracts `RegistryEntry` records.
pub fn crawl_and_validate_space_url(target: &str) -> Result<Vec<RegistryEntry>, String> {
    let trimmed = target.trim();
    if trimmed.is_empty() {
        return Err("Empty target URL".into());
    }

    // Handle built-in `space://` routes cleanly
    match trimmed {
        "space://saxon.studio/index.space" => {
            return extract_entries_from_sml(crate::spaces::DEFAULT_SML, trimmed);
        }
        "space://anne.local/index.space" => {
            return extract_entries_from_sml(crate::spaces::PORTAL_ANNE_SML, trimmed);
        }
        "space://sml.docs/reference.space" => {
            return extract_entries_from_sml(crate::spaces::SML_REFERENCE_SML, trimmed);
        }
        "space://prog.ring/hub.space" => {
            return extract_entries_from_sml(crate::spaces::PORTAL_PROG_RING_SML, trimmed);
        }
        "space://dsp.rust/main.space" => {
            return extract_entries_from_sml(crate::spaces::PORTAL_DSP_RUST_SML, trimmed);
        }
        _ => {}
    }

    let local_path = Path::new(trimmed);
    if local_path.exists() && local_path.is_file() {
        let raw = std::fs::read_to_string(local_path)
            .map_err(|e| format!("Failed reading local .space file '{}': {}", trimmed, e))?;
        return extract_entries_from_sml(&raw, trimmed);
    }

    let http_url = if let Some(rest) = trimmed.strip_prefix("space://") {
        if rest.starts_with("localhost") {
            format!("http://{}", rest)
        } else {
            format!("https://{}", rest)
        }
    } else {
        trimmed.to_string()
    };

    if !http_url.starts_with("http://") && !http_url.starts_with("https://") {
        return Err(format!(
            "Target '{}' is neither a local file nor an http(s)/space:// URL",
            trimmed
        ));
    }

    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(5))
        .timeout_read(Duration::from_secs(8))
        .build();

    let resp = agent
        .get(&http_url)
        .set("User-Agent", "SpaceDirectoryCrawler/0.9 (+space://spacelist.space)")
        .set(
            "Accept",
            "application/space+sml, text/space, text/sml, text/plain;q=0.9",
        )
        .call()
        .map_err(|e| format!("HTTP crawl failed for '{}': {}", http_url, e))?;

    let final_url = resp.get_url().to_string();
    let content_type = resp.header("Content-Type").unwrap_or("").to_ascii_lowercase();
    let body = resp
        .into_string()
        .map_err(|e| format!("Invalid UTF-8 response from '{}': {}", final_url, e))?;

    let trimmed_body = body.trim_start_matches('\u{feff}').trim_start();
    if !trimmed_body.starts_with("space ") && !trimmed_body.starts_with("space\"") && !content_type.contains("sml") {
        return Err(format!(
            "URL '{}' did not return a valid .space / SML root document (Content-Type: '{}')",
            final_url, content_type
        ));
    }

    extract_entries_from_sml(trimmed_body, &final_url)
}

/// Curated default seed registry for **SpacePages Directory** (`spacelist.space` & `spacelist.html`)
/// spanning all 5 Spatial Web categories!
pub fn default_seed_entries() -> Vec<RegistryEntry> {
    vec![
        RegistryEntry {
            id: "the-amber-conservatory".into(),
            title: "The Amber Conservatory".into(),
            url: "https://saxon.studio/index.space".into(),
            space_uri: "space://saxon.studio/index.space".into(),
            category: DirectoryCategory::MusicAndAudio,
            category_label: "Music & Audio".into(),
            author: "Michael & Anne Saxon".into(),
            version: "0.9.0".into(),
            tags: vec![
                "progressive rock".into(),
                "orchestral".into(),
                "flac".into(),
                "vr180".into(),
                "restoration".into(),
            ],
            description: "Theatrical concept albums, multi-part choral arrangements, lossless FLAC streaming, and Victorian plate restorations.".into(),
            verified: true,
            peer_portals: vec![
                "space://anne.local/index.space".into(),
                "space://prog.ring/hub.space".into(),
                "space://dsp.rust/main.space".into(),
            ],
        },
        RegistryEntry {
            id: "annes-lyric-study".into(),
            title: "Anne's Lyric Study".into(),
            url: "https://anne.saxon.studio/index.space".into(),
            space_uri: "space://anne.local/index.space".into(),
            category: DirectoryCategory::LibrettiAndLiterature,
            category_label: "Libretti & Literature".into(),
            author: "Anne Saxon".into(),
            version: "0.9.0".into(),
            tags: vec![
                "libretti".into(),
                "poetry".into(),
                "river dee".into(),
                "manuscripts".into(),
                "georgia".into(),
            ],
            description: "Poetic manuscripts, seasonal libretti, and theatrical verse studies typeset in Georgia and Trebuchet.".into(),
            verified: true,
            peer_portals: vec!["space://saxon.studio/index.space".into()],
        },
        RegistryEntry {
            id: "rust-audio-dsp-lab".into(),
            title: "Rust Audio DSP Lab".into(),
            url: "https://dsp.rust/main.space".into(),
            space_uri: "space://dsp.rust/main.space".into(),
            category: DirectoryCategory::CodeAndRust,
            category_label: "Rust & Code Labs".into(),
            author: "Spatial Audio Systems".into(),
            version: "0.9.0".into(),
            tags: vec![
                "rust".into(),
                "dsp".into(),
                "synthesizers".into(),
                "reverb".into(),
                "rodio".into(),
                "realtime".into(),
            ],
            description: "Zero-allocation Rust audio synthesis kernels, convolution reverbs, and real-time waveform visualizers.".into(),
            verified: true,
            peer_portals: vec!["space://saxon.studio/index.space".into()],
        },
        RegistryEntry {
            id: "prog-opera-guild-hub".into(),
            title: "Prog Opera Guild Hub".into(),
            url: "https://prog.ring/hub.space".into(),
            space_uri: "space://prog.ring/hub.space".into(),
            category: DirectoryCategory::WebringsAndPortals,
            category_label: "Webrings & Portals".into(),
            author: "Prog Ring Curators".into(),
            version: "0.9.0".into(),
            tags: vec![
                "webring".into(),
                "prog opera".into(),
                "concept albums".into(),
                "portal".into(),
                "guild".into(),
            ],
            description: "Peer-to-peer webring connecting independent progressive rock ensembles, theatrical composers, and concept-album studios.".into(),
            verified: true,
            peer_portals: vec![
                "space://saxon.studio/index.space".into(),
                "space://anne.local/index.space".into(),
            ],
        },
        RegistryEntry {
            id: "sml-standard-specification".into(),
            title: "SML Standard Elements & Font Suite".into(),
            url: "https://sml.docs/reference.space".into(),
            space_uri: "space://sml.docs/reference.space".into(),
            category: DirectoryCategory::CodeAndRust,
            category_label: "Rust & Code Labs".into(),
            author: "SpaceBrowser Spec Group".into(),
            version: "0.9.0".into(),
            tags: vec![
                "sml".into(),
                "specification".into(),
                "fonts".into(),
                "forms".into(),
                "sql".into(),
                "ide".into(),
            ],
            description: "Interactive reference guide to Spatial Markup Language v0.9 tags, 10 cross-platform fonts, reactive @state, and live SQL tables.".into(),
            verified: true,
            peer_portals: vec!["space://saxon.studio/index.space".into()],
        },
        RegistryEntry {
            id: "silver-halide-archive".into(),
            title: "Silver Halide Glass Plate Archive".into(),
            url: "https://halide.gallery/plates.space".into(),
            space_uri: "space://halide.gallery/plates.space".into(),
            category: DirectoryCategory::ArtAndGalleries,
            category_label: "Fine Art & Photography".into(),
            author: "Clara Vance".into(),
            version: "0.9.0".into(),
            tags: vec![
                "photography".into(),
                "glass plates".into(),
                "split_compare".into(),
                "restoration".into(),
                "monochrome".into(),
            ],
            description: "High-resolution 19th-century wet-collodion coastal glass plates with interactive before/after split-slider restorations.".into(),
            verified: true,
            peer_portals: vec!["space://saxon.studio/index.space".into()],
        },
        RegistryEntry {
            id: "solstice-vr180-pavilion".into(),
            title: "Solstice Stereoscopic VR180 Pavilion".into(),
            url: "https://vr180.art/pavilion.space".into(),
            space_uri: "space://vr180.art/pavilion.space".into(),
            category: DirectoryCategory::ArtAndGalleries,
            category_label: "Fine Art & Photography".into(),
            author: "Alistair Reid".into(),
            version: "0.9.0".into(),
            tags: vec![
                "vr180".into(),
                "stereoscopic".into(),
                "fine art".into(),
                "exhibition".into(),
                "3d".into(),
            ],
            description: "Immersive side-by-side stereoscopic architectural photography and candlelit cathedral acoustic captures.".into(),
            verified: true,
            peer_portals: vec!["space://prog.ring/hub.space".into()],
        },
        RegistryEntry {
            id: "chester-choral-consort".into(),
            title: "Chester Early Music & Choral Consort".into(),
            url: "https://choral.chester.uk/consort.space".into(),
            space_uri: "space://choral.chester.uk/consort.space".into(),
            category: DirectoryCategory::MusicAndAudio,
            category_label: "Music & Audio".into(),
            author: "St. Werburgh Ensemble".into(),
            version: "0.9.0".into(),
            tags: vec![
                "choral".into(),
                "polyphony".into(),
                "flac".into(),
                "woodwinds".into(),
                "live".into(),
            ],
            description: "Four-part vocal polyphony, baroque woodwind recitals, and uncompressed 24-bit studio stems.".into(),
            verified: true,
            peer_portals: vec!["space://anne.local/index.space".into()],
        },
        RegistryEntry {
            id: "northern-folio-press".into(),
            title: "Northern Folio & Broadside Press".into(),
            url: "https://foliopress.org/issue04.space".into(),
            space_uri: "space://foliopress.org/issue04.space".into(),
            category: DirectoryCategory::LibrettiAndLiterature,
            category_label: "Libretti & Literature".into(),
            author: "Eleanor & Thomas Marsh".into(),
            version: "0.9.0".into(),
            tags: vec![
                "literature".into(),
                "essays".into(),
                "typography".into(),
                "anthology".into(),
                "serif".into(),
            ],
            description: "Quarterly spatial journal of serialized fiction, stage libretti, and essays on distraction-free digital reading.".into(),
            verified: true,
            peer_portals: vec!["space://anne.local/index.space".into()],
        },
    ]
}

/// Writes `registry.sml`, `directory.json`, `directory.sml`, `spacelist.space`, and `yellowpages.space`
/// to `workspace_root` so both **SpaceBrowser** and any static web server / CDN can serve them immediately.
pub fn write_directory_artifacts(
    index: &DirectoryIndex,
    workspace_root: &Path,
) -> Result<(), String> {
    let dir_folder = workspace_root.join("directory");
    std::fs::create_dir_all(&dir_folder)
        .map_err(|e| format!("Failed creating directory folder: {}", e))?;

    std::fs::write(dir_folder.join("registry.sml"), index.to_registry_sml_document())
        .map_err(|e| format!("Failed writing registry.sml: {}", e))?;
    std::fs::write(dir_folder.join("directory.json"), index.to_directory_json())
        .map_err(|e| format!("Failed writing directory.json: {}", e))?;
    std::fs::write(dir_folder.join("directory.sml"), index.to_directory_sml())
        .map_err(|e| format!("Failed writing directory.sml: {}", e))?;

    let portal_sml = index.to_spacelist_portal_sml();
    std::fs::write(workspace_root.join("spacelist.space"), &portal_sml)
        .map_err(|e| format!("Failed writing spacelist.space: {}", e))?;
    std::fs::write(workspace_root.join("yellowpages.space"), &portal_sml)
        .map_err(|e| format!("Failed writing yellowpages.space: {}", e))?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_registry_schema_extraction_inverted_index_and_portal_export() {
        let sample_registry_sml = r#"
space "Directory Entry" {
    registry {
        title: "The Amber Conservatory"
        url: "https://saxon.studio/index.space"
        category: "Music & Audio"
        author: "Michael & Anne Saxon"
        tags: "progressive rock, orchestral, flac, vr180"
        description: "Theatrical concept albums and photographic restorations."
    }
}
"#;
        let extracted =
            extract_entries_from_sml(sample_registry_sml, "https://saxon.studio/index.space")
                .expect("valid registry.sml");
        assert_eq!(extracted.len(), 1);
        assert_eq!(extracted[0].title, "The Amber Conservatory");
        assert_eq!(extracted[0].category, DirectoryCategory::MusicAndAudio);
        assert!(extracted[0].tags.contains(&"flac".to_string()));

        // Build full index from default seed entries and test Inverted Index + Prefix Trie
        let index = DirectoryIndex::from_entries(default_seed_entries());
        assert!(index.entries.len() >= 9);

        // Prefix + multi-keyword query
        let flac_hits = index.search("prog flac", None);
        assert_eq!(flac_hits.len(), 1);
        assert_eq!(flac_hits[0].title, "The Amber Conservatory");

        // Category + keyword filter
        let rust_hits = index.search("dsp", Some("code"));
        assert_eq!(rust_hits.len(), 1);
        assert_eq!(rust_hits[0].title, "Rust Audio DSP Lab");

        // Generated portal SML must parse cleanly with SmlParser!
        let portal_sml = index.to_spacelist_portal_sml();
        let mut p = SmlParser::new(&portal_sml);
        let ast = p.parse_document().expect("spacelist.space SML must parse cleanly");
        assert!(ast.title.as_deref().unwrap_or("").contains("SpacePages"));

        // Generated JSON must contain schema, inverted_index, and entries
        let json = index.to_directory_json();
        assert!(json.contains("\"schema\": \"spacepages.directory/v0.9\""));
        assert!(json.contains("\"inverted_index\":"));
    }
}
