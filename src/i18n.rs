use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{OnceLock, RwLock};

/// A localized or regional website link bundled with a language pack.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalSiteLink {
    pub label: String,
    pub url: String,
}

/// Complete language pack loaded from built-in defaults, `languages/*.json`,
/// or user-imported `~/.space_browser/languages/*.json`.
#[derive(Debug, Clone)]
pub struct LanguagePack {
    pub code: String,
    pub name: String,
    pub native_name: String,
    pub flag: String,
    pub local_home: String,
    pub local_directory: String,
    pub local_sites: Vec<LocalSiteLink>,
    pub strings: HashMap<String, String>,
    pub is_user_imported: bool,
}

impl LanguagePack {
    pub fn display_label(&self) -> String {
        if self.flag.is_empty() {
            format!("{} ({})", self.native_name, self.name)
        } else if self.native_name.eq_ignore_ascii_case(&self.name) {
            format!("{} {}", self.flag, self.native_name)
        } else {
            format!("{} {} ({})", self.flag, self.native_name, self.name)
        }
    }

    pub fn from_json(raw: &str, code_hint: Option<&str>, is_user_imported: bool) -> Result<Self, String> {
        let val = parse_json(raw)?;
        let obj = match val {
            JsonVal::Object(map) => map,
            _ => return Err("Language pack root must be a JSON object".into()),
        };

        let code = obj
            .get("code")
            .and_then(|v| v.as_str())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .or_else(|| code_hint.map(|s| s.trim().to_string()))
            .filter(|s| !s.is_empty())
            .ok_or_else(|| "Language pack is missing a non-empty \"code\" field".to_string())?;

        let name = obj
            .get("name")
            .and_then(|v| v.as_str())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| code.clone());

        let native_name = obj
            .get("native_name")
            .and_then(|v| v.as_str())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| name.clone());

        let flag = obj
            .get("flag")
            .and_then(|v| v.as_str())
            .map(|s| s.trim().to_string())
            .unwrap_or_else(|| "🌐".to_string());

        let local_home = obj
            .get("local_home")
            .and_then(|v| v.as_str())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "home.space".to_string());

        let local_directory = obj
            .get("local_directory")
            .and_then(|v| v.as_str())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "space://directory".to_string());

        let mut local_sites = Vec::new();
        if let Some(JsonVal::Array(arr)) = obj.get("local_sites") {
            for item in arr {
                if let JsonVal::Object(site_obj) = item {
                    let label = site_obj
                        .get("label")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .trim()
                        .to_string();
                    let url = site_obj
                        .get("url")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .trim()
                        .to_string();
                    if !label.is_empty() && !url.is_empty() {
                        local_sites.push(LocalSiteLink { label, url });
                    }
                }
            }
        }

        let mut strings = HashMap::new();
        if let Some(JsonVal::Object(str_obj)) = obj.get("strings") {
            for (k, v) in str_obj {
                if let Some(s) = v.as_str() {
                    strings.insert(k.clone(), s.to_string());
                }
            }
        }

        Ok(Self {
            code,
            name,
            native_name,
            flag,
            local_home,
            local_directory,
            local_sites,
            strings,
            is_user_imported,
        })
    }

    pub fn to_json_pretty(&self) -> String {
        let mut out = String::new();
        out.push_str("{\n");
        out.push_str(&format!("  \"code\": \"{}\",\n", json_escape(&self.code)));
        out.push_str(&format!("  \"name\": \"{}\",\n", json_escape(&self.name)));
        out.push_str(&format!(
            "  \"native_name\": \"{}\",\n",
            json_escape(&self.native_name)
        ));
        out.push_str(&format!("  \"flag\": \"{}\",\n", json_escape(&self.flag)));
        out.push_str(&format!(
            "  \"local_home\": \"{}\",\n",
            json_escape(&self.local_home)
        ));
        out.push_str(&format!(
            "  \"local_directory\": \"{}\",\n",
            json_escape(&self.local_directory)
        ));

        out.push_str("  \"local_sites\": [\n");
        for (i, site) in self.local_sites.iter().enumerate() {
            let comma = if i + 1 < self.local_sites.len() { "," } else { "" };
            out.push_str(&format!(
                "    {{ \"label\": \"{}\", \"url\": \"{}\" }}{}\n",
                json_escape(&site.label),
                json_escape(&site.url),
                comma
            ));
        }
        out.push_str("  ],\n");

        out.push_str("  \"strings\": {\n");
        let sorted: BTreeMap<&String, &String> = self.strings.iter().collect();
        let len = sorted.len();
        for (i, (k, v)) in sorted.into_iter().enumerate() {
            let comma = if i + 1 < len { "," } else { "" };
            out.push_str(&format!(
                "    \"{}\": \"{}\"{}\n",
                json_escape(k),
                json_escape(v),
                comma
            ));
        }
        out.push_str("  }\n");
        out.push_str("}\n");
        out
    }
}

const BUILTIN_PACKS: &[(&str, &str)] = &[
    ("en", include_str!("../languages/en.json")),
    ("es", include_str!("../languages/es.json")),
    ("fr", include_str!("../languages/fr.json")),
    ("de", include_str!("../languages/de.json")),
    ("pt", include_str!("../languages/pt.json")),
    ("it", include_str!("../languages/it.json")),
    ("nl", include_str!("../languages/nl.json")),
    ("pl", include_str!("../languages/pl.json")),
    ("ru", include_str!("../languages/ru.json")),
    ("zh-CN", include_str!("../languages/zh-CN.json")),
    ("ja", include_str!("../languages/ja.json")),
    ("ko", include_str!("../languages/ko.json")),
    ("hi", include_str!("../languages/hi.json")),
    ("ar", include_str!("../languages/ar.json")),
    ("bn", include_str!("../languages/bn.json")),
    ("id", include_str!("../languages/id.json")),
    ("ur", include_str!("../languages/ur.json")),
];

struct I18nState {
    active_code: String,
    prefer_localized_sites: bool,
    packs: HashMap<String, LanguagePack>,
}

impl I18nState {
    fn load_initial() -> Self {
        let mut state = Self {
            active_code: "en".to_string(),
            prefer_localized_sites: true,
            packs: HashMap::new(),
        };
        state.reload_packs_from_sources();
        state.load_prefs();
        if !state.packs.contains_key(&state.active_code) {
            state.active_code = "en".to_string();
        }
        state
    }

    fn reload_packs_from_sources(&mut self) {
        self.packs.clear();

        // 1. Embedded built-in 12 languages (guaranteed baseline)
        for (code, raw) in BUILTIN_PACKS {
            if let Ok(pack) = LanguagePack::from_json(raw, Some(code), false) {
                self.packs.insert(pack.code.clone(), pack);
            }
        }

        // 2. Sibling `languages/` next to executable & current working directory
        let mut search_dirs: Vec<(PathBuf, bool)> = Vec::new();
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                search_dirs.push((dir.join("languages"), false));
            }
        }
        if let Ok(cwd) = std::env::current_dir() {
            search_dirs.push((cwd.join("languages"), false));
        }
        // 3. User-imported packs in `~/.space_browser/languages/` (highest priority)
        if let Some(user_dir) = user_languages_dir() {
            search_dirs.push((user_dir, true));
        }

        for (dir, is_user) in search_dirs {
            if let Ok(entries) = std::fs::read_dir(&dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path
                        .extension()
                        .and_then(|e| e.to_str())
                        .map(|e| e.eq_ignore_ascii_case("json"))
                        .unwrap_or(false)
                    {
                        if let Ok(raw) = std::fs::read_to_string(&path) {
                            let hint = path.file_stem().and_then(|s| s.to_str());
                            if let Ok(pack) = LanguagePack::from_json(&raw, hint, is_user) {
                                self.packs.insert(pack.code.clone(), pack);
                            }
                        }
                    }
                }
            }
        }
    }

    fn load_prefs(&mut self) {
        if let Some(path) = language_prefs_path() {
            if let Ok(raw) = std::fs::read_to_string(&path) {
                if let Ok(JsonVal::Object(obj)) = parse_json(&raw) {
                    if let Some(code) = obj.get("active_code").and_then(|v| v.as_str()) {
                        let trimmed = code.trim();
                        if !trimmed.is_empty() {
                            self.active_code = trimmed.to_string();
                        }
                    }
                    if let Some(JsonVal::Bool(pref)) = obj.get("prefer_localized_sites") {
                        self.prefer_localized_sites = *pref;
                    }
                }
            }
        }
    }

    fn save_prefs(&self) {
        if let Some(path) = language_prefs_path() {
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let json = format!(
                "{{\n  \"active_code\": \"{}\",\n  \"prefer_localized_sites\": {}\n}}\n",
                json_escape(&self.active_code),
                if self.prefer_localized_sites {
                    "true"
                } else {
                    "false"
                }
            );
            let _ = std::fs::write(path, json);
        }
    }
}

static I18N_GLOBAL: OnceLock<RwLock<I18nState>> = OnceLock::new();

fn global_state() -> &'static RwLock<I18nState> {
    I18N_GLOBAL.get_or_init(|| RwLock::new(I18nState::load_initial()))
}

fn config_root_dir() -> Option<PathBuf> {
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)?;
    Some(home.join(".space_browser"))
}

pub fn user_languages_dir() -> Option<PathBuf> {
    Some(config_root_dir()?.join("languages"))
}

/// Locates the bundled `languages/external/` directory containing optional importable packs.
pub fn external_languages_dir() -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("languages").join("external"));
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join("languages").join("external"));
    }
    candidates.push(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("languages")
            .join("external"),
    );
    candidates.into_iter().find(|p| p.is_dir())
}

fn language_prefs_path() -> Option<PathBuf> {
    Some(config_root_dir()?.join("language_prefs.json"))
}

/// Translates an English UI key into the currently active language,
/// automatically preserving leading icon/emoji prefixes (e.g. `"📂 "`, `"🏠 "`, `"</> "`)
/// and trailing UI suffixes (`" ▾"`, `" →"`) when the core text is translated.
/// Falls back cleanly to `key` if no translation is present.
pub fn tr(key: &str) -> String {
    if let Ok(state) = global_state().read() {
        if let Some(pack) = state.packs.get(&state.active_code) {
            // 1. Exact full-string match
            if let Some(val) = pack.strings.get(key) {
                if !val.is_empty() {
                    return val.clone();
                }
            }

            // 2. Strip optional trailing suffix (" ▾", " →") and/or leading icon prefix
            let (body, suffix) = if let Some(b) = key.strip_suffix(" ▾") {
                (b, " ▾")
            } else if let Some(b) = key.strip_suffix(" →") {
                (b, " →")
            } else {
                (key, "")
            };

            if !suffix.is_empty() {
                if let Some(val) = pack.strings.get(body) {
                    if !val.is_empty() {
                        return format!("{}{}", val, suffix);
                    }
                }
            }

            // Strip one or more leading non-alphabetic icon tokens (e.g. "📂 ", "+ 🗺 ", "🔗🖼 ")
            let mut prefix_end = 0usize;
            let mut cursor = body;
            while let Some((tok, rest)) = cursor.split_once(' ') {
                if !tok.is_empty() && !tok.chars().any(|c| c.is_ascii_alphabetic()) {
                    prefix_end += tok.len() + 1;
                    cursor = rest;
                } else {
                    break;
                }
            }
            if prefix_end > 0 {
                let prefix = &body[..prefix_end];
                if let Some(val) = pack.strings.get(cursor) {
                    if !val.is_empty() {
                        return format!("{}{}{}", prefix, val, suffix);
                    }
                }
            }
        }
    }
    key.to_string()
}

pub fn active_code() -> String {
    global_state()
        .read()
        .map(|s| s.active_code.clone())
        .unwrap_or_else(|_| "en".to_string())
}

pub fn active_pack() -> LanguagePack {
    if let Ok(state) = global_state().read() {
        if let Some(p) = state.packs.get(&state.active_code) {
            return p.clone();
        }
        if let Some(p) = state.packs.get("en") {
            return p.clone();
        }
    }
    LanguagePack::from_json(BUILTIN_PACKS[0].1, Some("en"), false).expect("valid en.json")
}

/// Returns all loaded language packs sorted with English first, then by language name.
pub fn available_packs() -> Vec<LanguagePack> {
    let mut list: Vec<LanguagePack> = global_state()
        .read()
        .map(|s| s.packs.values().cloned().collect())
        .unwrap_or_default();
    list.sort_by(|a, b| {
        if a.code == "en" {
            std::cmp::Ordering::Less
        } else if b.code == "en" {
            std::cmp::Ordering::Greater
        } else {
            a.name.to_lowercase().cmp(&b.name.to_lowercase())
        }
    });
    list
}

/// Switches the active UI language immediately and persists the choice for both Browser & IDE.
pub fn set_language(code: &str) -> Option<LanguagePack> {
    let mut state = global_state().write().ok()?;
    let target = state.packs.get(code).cloned()?;
    state.active_code = target.code.clone();
    state.save_prefs();
    Some(target)
}

pub fn prefer_localized_sites() -> bool {
    global_state()
        .read()
        .map(|s| s.prefer_localized_sites)
        .unwrap_or(true)
}

pub fn set_prefer_localized_sites(enabled: bool) {
    if let Ok(mut state) = global_state().write() {
        state.prefer_localized_sites = enabled;
        state.save_prefs();
    }
}

/// Reloads all language packs from disk (`languages/` and `~/.space_browser/languages/`).
pub fn reload_packs() -> usize {
    if let Ok(mut state) = global_state().write() {
        state.reload_packs_from_sources();
        if !state.packs.contains_key(&state.active_code) {
            state.active_code = "en".to_string();
        }
        return state.packs.len();
    }
    0
}

/// Imports a user-supplied JSON language pack, validates it, saves a copy into
/// `~/.space_browser/languages/<code>.json`, registers it, and activates it immediately.
pub fn import_language_pack_json(
    raw: &str,
    filename_hint: Option<&str>,
) -> Result<LanguagePack, String> {
    let pack = LanguagePack::from_json(raw, filename_hint, true)?;

    // Sanitize code for filename safety
    let safe_code: String = pack
        .code
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect();
    if safe_code.is_empty() {
        return Err("Language pack \"code\" must contain alphanumeric characters".into());
    }

    if let Some(user_dir) = user_languages_dir() {
        let _ = std::fs::create_dir_all(&user_dir);
        let dest = user_dir.join(format!("{}.json", safe_code));
        std::fs::write(&dest, pack.to_json_pretty())
            .map_err(|e| format!("Failed saving imported language pack: {}", e))?;
    }

    if let Ok(mut state) = global_state().write() {
        state.packs.insert(pack.code.clone(), pack.clone());
        state.active_code = pack.code.clone();
        state.save_prefs();
    }

    Ok(pack)
}

/// Returns a complete, pretty-printed `en.json` template containing all translatable UI keys.
pub fn export_english_template_json() -> String {
    if let Ok(state) = global_state().read() {
        if let Some(en) = state.packs.get("en") {
            return en.to_json_pretty();
        }
    }
    BUILTIN_PACKS[0].1.to_string()
}

/// When `prefer_localized_sites` is enabled and the active language is non-English,
/// resolves a local `.space` file to a localized sibling if one exists on disk:
/// 1. `<dir>/<stem>.<lang>.<ext>` (e.g. `home.es.space`, `home.zh-CN.space`)
/// 2. `<dir>/<lang>/<filename>` (e.g. `media/es/home.space`)
pub fn resolve_localized_local_path(path: &Path) -> Option<PathBuf> {
    if !prefer_localized_sites() {
        return None;
    }
    let lang = active_code();
    if lang.is_empty() || lang.eq_ignore_ascii_case("en") {
        return None;
    }
    let parent = path.parent()?;
    let stem = path.file_stem()?.to_str()?;
    let ext = path.extension()?.to_str()?;
    let file_name = path.file_name()?.to_str()?;

    // Avoid double-suffixing if already localized (e.g., `home.es.space`)
    let lang_suffix = format!(".{}", lang);
    if stem.ends_with(&lang_suffix) {
        return None;
    }

    // 1. Sibling `stem.<lang>.ext`
    let candidate_sibling = parent.join(format!("{}.{}.{}", stem, lang, ext));
    if candidate_sibling.is_file() {
        return Some(candidate_sibling);
    }

    // Also try primary subtag (e.g. `zh` for `zh-CN`)
    if let Some((primary, _)) = lang.split_once('-') {
        let candidate_primary = parent.join(format!("{}.{}.{}", stem, primary, ext));
        if candidate_primary.is_file() {
            return Some(candidate_primary);
        }
    }

    // 2. Subfolder `<parent>/<lang>/<filename>`
    let candidate_sub = parent.join(&lang).join(file_name);
    if candidate_sub.is_file() {
        return Some(candidate_sub);
    }

    None
}

// ---------------------------------------------------------------------------
// Minimal zero-dependency UTF-8 JSON parser & escaper
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
enum JsonVal {
    Object(HashMap<String, JsonVal>),
    Array(Vec<JsonVal>),
    Str(String),
    Bool(bool),
    Num,
    Null,
}

impl JsonVal {
    fn as_str(&self) -> Option<&str> {
        match self {
            JsonVal::Str(s) => Some(s.as_str()),
            _ => None,
        }
    }
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

struct JsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonParser<'a> {
    fn new(input: &'a str) -> Self {
        let bytes = input.as_bytes();
        let pos = if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
            3 // skip UTF-8 BOM
        } else {
            0
        };
        Self { bytes, pos }
    }

    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len() {
            match self.bytes[self.pos] {
                b' ' | b'\t' | b'\n' | b'\r' => self.pos += 1,
                _ => break,
            }
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn parse_value(&mut self) -> Result<JsonVal, String> {
        self.skip_ws();
        match self.peek() {
            Some(b'{') => self.parse_object(),
            Some(b'[') => self.parse_array(),
            Some(b'"') => self.parse_string().map(JsonVal::Str),
            Some(b't') => self.parse_literal(b"true", JsonVal::Bool(true)),
            Some(b'f') => self.parse_literal(b"false", JsonVal::Bool(false)),
            Some(b'n') => self.parse_literal(b"null", JsonVal::Null),
            Some(b'-') | Some(b'0'..=b'9') => self.parse_number(),
            Some(c) => Err(format!(
                "Unexpected character '{}' at byte {}",
                c as char, self.pos
            )),
            None => Err("Unexpected end of JSON input".into()),
        }
    }

    fn parse_literal(&mut self, lit: &[u8], val: JsonVal) -> Result<JsonVal, String> {
        if self.bytes[self.pos..].starts_with(lit) {
            self.pos += lit.len();
            Ok(val)
        } else {
            Err(format!("Invalid JSON literal at byte {}", self.pos))
        }
    }

    fn parse_number(&mut self) -> Result<JsonVal, String> {
        while self.pos < self.bytes.len() {
            match self.bytes[self.pos] {
                b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9' => self.pos += 1,
                _ => break,
            }
        }
        Ok(JsonVal::Num)
    }

    fn parse_object(&mut self) -> Result<JsonVal, String> {
        self.pos += 1; // '{'
        let mut map = HashMap::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(JsonVal::Object(map));
        }
        loop {
            self.skip_ws();
            let key = self.parse_string()?;
            self.skip_ws();
            if self.peek() != Some(b':') {
                return Err(format!("Expected ':' at byte {}", self.pos));
            }
            self.pos += 1;
            let val = self.parse_value()?;
            map.insert(key, val);
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    break;
                }
                _ => return Err(format!("Expected ',' or '}}' at byte {}", self.pos)),
            }
        }
        Ok(JsonVal::Object(map))
    }

    fn parse_array(&mut self) -> Result<JsonVal, String> {
        self.pos += 1; // '['
        let mut arr = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(JsonVal::Array(arr));
        }
        loop {
            let val = self.parse_value()?;
            arr.push(val);
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    break;
                }
                _ => return Err(format!("Expected ',' or ']' at byte {}", self.pos)),
            }
        }
        Ok(JsonVal::Array(arr))
    }

    fn parse_hex4(&mut self) -> Result<u16, String> {
        if self.pos + 4 > self.bytes.len() {
            return Err("Incomplete \\uXXXX escape".into());
        }
        let hex_str = std::str::from_utf8(&self.bytes[self.pos..self.pos + 4])
            .map_err(|_| "Invalid UTF-8 in \\uXXXX escape".to_string())?;
        self.pos += 4;
        u16::from_str_radix(hex_str, 16)
            .map_err(|_| format!("Invalid hex escape \\u{}", hex_str))
    }

    fn parse_string(&mut self) -> Result<String, String> {
        if self.peek() != Some(b'"') {
            return Err(format!("Expected '\"' at byte {}", self.pos));
        }
        self.pos += 1;
        let mut out = String::new();
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            if b == b'"' {
                self.pos += 1;
                return Ok(out);
            }
            if b == b'\\' {
                self.pos += 1;
                let esc = self
                    .peek()
                    .ok_or_else(|| "Unexpected EOF in string escape".to_string())?;
                self.pos += 1;
                match esc {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'b' => out.push('\u{0008}'),
                    b'f' => out.push('\u{000C}'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    b'u' => {
                        let code = self.parse_hex4()?;
                        if (0xD800..=0xDBFF).contains(&code) {
                            // High surrogate: expect \uXXXX low surrogate
                            if self.pos + 2 <= self.bytes.len()
                                && self.bytes[self.pos] == b'\\'
                                && self.bytes[self.pos + 1] == b'u'
                            {
                                self.pos += 2;
                                let low = self.parse_hex4()?;
                                if (0xDC00..=0xDFFF).contains(&low) {
                                    let cp = 0x10000
                                        + (((code as u32 - 0xD800) << 10)
                                            | (low as u32 - 0xDC00));
                                    if let Some(ch) = char::from_u32(cp) {
                                        out.push(ch);
                                    }
                                }
                            }
                        } else if let Some(ch) = char::from_u32(code as u32) {
                            out.push(ch);
                        }
                    }
                    other => out.push(other as char),
                }
            } else {
                // Decode full UTF-8 char slice starting at self.pos
                let rest = std::str::from_utf8(&self.bytes[self.pos..])
                    .map_err(|_| "Invalid UTF-8 inside JSON string".to_string())?;
                let ch = rest.chars().next().unwrap();
                out.push(ch);
                self.pos += ch.len_utf8();
            }
        }
        Err("Unterminated JSON string".into())
    }
}

fn parse_json(raw: &str) -> Result<JsonVal, String> {
    let mut parser = JsonParser::new(raw);
    parser.parse_value()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_all_17_builtin_language_packs_parse_cleanly() {
        assert_eq!(BUILTIN_PACKS.len(), 17);
        for (code, raw) in BUILTIN_PACKS {
            let pack = LanguagePack::from_json(raw, Some(code), false)
                .unwrap_or_else(|e| panic!("Pack {} failed to parse: {}", code, e));
            assert_eq!(&pack.code, code);
            assert!(!pack.native_name.is_empty());
            assert!(!pack.local_sites.is_empty(), "Pack {} has no local_sites", code);
            assert!(
                pack.strings.contains_key("Languages"),
                "Pack {} missing Languages key",
                code
            );
            // Round-trip serialization check
            let serialized = pack.to_json_pretty();
            let reparsed = LanguagePack::from_json(&serialized, Some(code), false)
                .expect("Round-trip JSON parse failed");
            assert_eq!(reparsed.strings.get("Languages"), pack.strings.get("Languages"));
            assert_eq!(reparsed.local_sites, pack.local_sites);
        }
    }

    #[test]
    fn test_unicode_escape_and_surrogate_pair() {
        let raw = r#"{"code":"sv","name":"Swedish","native_name":"Svenska","flag":"\uD83C\uDDF8\uD83C\uDDEA","strings":{"Menu":"Meny"}}"#;
        let pack = LanguagePack::from_json(raw, None, true).expect("parse sv");
        assert_eq!(pack.code, "sv");
        assert_eq!(pack.flag, "🇸🇪");
        assert_eq!(pack.strings.get("Menu").map(|s| s.as_str()), Some("Meny"));
    }

    #[test]
    fn test_all_external_language_packs_parse_cleanly() {
        let ext_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("languages")
            .join("external");
        let entries: Vec<PathBuf> = std::fs::read_dir(&ext_dir)
            .expect("languages/external directory should exist")
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("json"))
            .collect();
        assert_eq!(entries.len(), 51);
        for path in entries {
            let raw = std::fs::read_to_string(&path).expect("read external pack");
            let hint = path.file_stem().and_then(|s| s.to_str());
            let pack = LanguagePack::from_json(&raw, hint, true)
                .unwrap_or_else(|e| panic!("External pack {} failed: {}", path.display(), e));
            assert!(!pack.native_name.is_empty());
            assert!(!pack.local_sites.is_empty());
            assert!(pack.strings.len() >= 88);
        }
    }
}
